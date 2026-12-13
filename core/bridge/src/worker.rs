use crate::client::before;
use crate::config::{WorkerJson, validate_api_key};
use crate::ffi::{
    CALL_FAILED, CALL_OK, KIND_ACTIVITY_COMPLETED, KIND_ACTIVITY_TASK, KIND_SHUTDOWN_FINALIZED,
    KIND_WORKFLOW_ACTIVATION, KIND_WORKFLOW_COMPLETED, STATUS_OK, bytes, call, construct, guard,
    object, panic_message, release, required,
};
use crate::queue::{Queue, error_status};
use crate::runtime::TpbRuntime;
use futures_util::{FutureExt, future::BoxFuture};
use prost::Message;
use std::{
    collections::HashMap,
    ffi::c_char,
    fmt::Display,
    future::Future,
    panic::AssertUnwindSafe,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use temporalio_client::Connection;
use temporalio_common::protos::{
    coresdk::{
        ActivityHeartbeat, ActivityTaskCompletion, activity_result::ActivityExecutionResult,
        activity_task::activity_task, workflow_completion::WorkflowActivationCompletion,
    },
    temporal::api::failure::v1::{ApplicationFailureInfo, Failure, failure::FailureInfo},
};
use temporalio_sdk_core::{PollError, Worker};
use tokio::sync::{OwnedRwLockReadGuard, RwLock};

const FINALIZED: &str = "Worker is already finalized";
const SHUTTING_DOWN: &str = "Worker is shutting down";
const WORKER_SHUTDOWN: &str = "WorkerShutdown";
const CONNECTION_TIMEOUT: &str = "Connection failed: connection timeout expired";

type Core = OwnedRwLockReadGuard<Option<Worker>, Worker>;
type Polled<'a, T> = BoxFuture<'a, Result<T, PollError>>;
type Completed<'a, E> = BoxFuture<'a, Result<(), E>>;

pub struct TpbWorker {
    worker: Arc<RwLock<Option<Worker>>>,
    shutdown_initiated: AtomicBool,
    finalize_claimed: AtomicBool,
    activities_polled: AtomicBool,
    queue: Arc<Queue>,
}

impl TpbWorker {
    pub fn new(worker: Worker, queue: Arc<Queue>) -> Self {
        Self {
            worker: Arc::new(RwLock::new(Some(worker))),
            shutdown_initiated: AtomicBool::new(false),
            finalize_claimed: AtomicBool::new(false),
            activities_polled: AtomicBool::new(false),
            queue,
        }
    }

    fn core(&self, tag: u64, kind: i32) -> Option<Core> {
        let core = self
            .worker
            .clone()
            .try_read_owned()
            .ok()
            .and_then(|worker| OwnedRwLockReadGuard::try_map(worker, Option::as_ref).ok());
        if core.is_none() {
            self.queue.push_error(tag, kind, FINALIZED.into());
        }
        core
    }

    fn with_core<R>(&self, body: impl FnOnce(&Worker) -> R) -> Option<R> {
        let worker = self.worker.try_read().ok()?;
        let core = worker.as_ref()?;
        let _guard = self.queue.handle.enter();
        Some(body(core))
    }

    fn call(&self, body: impl FnOnce(&Worker)) -> i32 {
        self.with_core(body).map_or(CALL_FAILED, |()| CALL_OK)
    }

    fn set_api_key(&self, api_key: Option<String>) -> i32 {
        let set = self.with_core(|core| {
            core.get_client_connection()
                .map(|connection| connection.set_api_key(api_key))
        });
        match set {
            Some(Some(())) => CALL_OK,
            _ => CALL_FAILED,
        }
    }

    fn initiate_shutdown(&self) -> i32 {
        if self.shutdown_initiated.load(Ordering::Acquire) {
            return CALL_OK;
        }
        let status = self.call(Worker::initiate_shutdown);
        if status == CALL_OK {
            self.shutdown_initiated.store(true, Ordering::Release);
        }
        status
    }

    fn claim_finalize(
        &self,
        detached: bool,
    ) -> Option<impl Future<Output = Result<(), String>> + Send + 'static> {
        if self.initiate_shutdown() != CALL_OK || self.finalize_claimed.swap(true, Ordering::AcqRel)
        {
            return None;
        }
        let activities_polled = self.activities_polled.load(Ordering::Acquire);
        let worker = self.worker.clone();
        Some(async move {
            let registration = worker.read().await.as_ref().and_then(|core| {
                core.get_client_connection()
                    .map(|connection| (connection.workers(), core.worker_instance_key()))
            });
            let finalized = AssertUnwindSafe(finalize_worker(&worker, detached, activities_polled))
                .catch_unwind()
                .await;
            if matches!(finalized, Ok(Ok(()))) {
                return Ok(());
            }
            if let Some((workers, key)) = registration {
                let _ = workers.unregister_slot_provider(key);
                let _ = workers.finalize_unregister(key);
            }
            match finalized {
                Ok(result) => result,
                Err(panic) => {
                    let message = panic_message(panic);
                    drop(worker.write().await.take());
                    Err(message)
                }
            }
        })
    }

    fn poll<T: Message + 'static>(
        &self,
        tag: u64,
        kind: i32,
        poll: for<'a> fn(&'a Worker) -> Polled<'a, T>,
    ) {
        let Some(core) = self.core(tag, kind) else {
            return;
        };
        let queue = self.queue.clone();
        self.queue.handle.spawn(async move {
            let polled = AssertUnwindSafe(async { queue.push_poll(tag, kind, poll(&core).await) })
                .catch_unwind()
                .await;
            if let Err(panic) = polled {
                queue.push_error(tag, kind, panic_message(panic));
            }
            drop(core);
        });
    }

    fn complete<C, E>(
        &self,
        tag: u64,
        kind: i32,
        data: Result<&[u8], String>,
        complete: for<'a> fn(&'a Worker, C) -> Completed<'a, E>,
    ) where
        C: Message + Default + Send + 'static,
        E: Display + 'static,
    {
        let completion = match data
            .and_then(|data| C::decode(data).map_err(|e| format!("Decode failure: {e}")))
        {
            Ok(completion) => completion,
            Err(message) => return self.queue.push_error(tag, kind, message),
        };
        let Some(core) = self.core(tag, kind) else {
            return;
        };
        let queue = self.queue.clone();
        self.queue.handle.spawn(async move {
            let result = AssertUnwindSafe(async {
                complete(&core, completion).await.map_err(|e| e.to_string())
            })
            .catch_unwind()
            .await
            .unwrap_or_else(|panic| Err(panic_message(panic)));
            if let Err(message) = result {
                queue.push_error(tag, kind, message);
            }
            drop(core);
        });
    }
}

impl Drop for TpbWorker {
    fn drop(&mut self) {
        let Some(finalize) = self.claim_finalize(true) else {
            return;
        };
        let queue = self.queue.clone();
        self.queue.handle.spawn(async move {
            let finalized = AssertUnwindSafe(finalize)
                .catch_unwind()
                .await
                .unwrap_or_else(|panic| Err(panic_message(panic)));
            if let Err(message) = finalized {
                queue.push_log("ERROR", env!("CARGO_CRATE_NAME"), &message, &HashMap::new());
            }
        });
    }
}

async fn finalize_worker(
    worker: &RwLock<Option<Worker>>,
    detached: bool,
    activities_polled: bool,
) -> Result<(), String> {
    let mut shutdown = Ok(());
    if !detached {
        let draining = worker.read().await;
        if let Some(core) = draining.as_ref() {
            if !activities_polled {
                drain_unpolled_activities(core, false).await;
            }
            shutdown = shutdown_result(core).await;
        }
    }
    let core = worker
        .write()
        .await
        .take()
        .ok_or_else(|| FINALIZED.to_owned())?;
    if detached {
        tokio::join!(
            drain_detached_workflows(&core),
            drain_unpolled_activities(&core, true)
        );
        shutdown = shutdown_result(&core).await;
    }
    cleaned_up(shutdown, core).await
}

async fn shutdown_result(core: &Worker) -> Result<(), String> {
    AssertUnwindSafe(core.shutdown())
        .catch_unwind()
        .await
        .map_err(panic_message)
}

async fn cleaned_up(shutdown: Result<(), String>, core: Worker) -> Result<(), String> {
    let cleanup = AssertUnwindSafe(core.finalize_shutdown())
        .catch_unwind()
        .await
        .map_err(panic_message);
    match (shutdown, cleanup) {
        (Err(first), Err(second)) => Err(format!("{first}\n{second}")),
        (first, second) => first.and(second),
    }
}

fn worker_shutdown_failure(non_retryable: bool) -> Failure {
    Failure {
        message: SHUTTING_DOWN.into(),
        failure_info: Some(FailureInfo::ApplicationFailureInfo(
            ApplicationFailureInfo {
                r#type: WORKER_SHUTDOWN.into(),
                non_retryable,
                ..Default::default()
            },
        )),
        ..Default::default()
    }
}

async fn drain_detached_workflows(core: &Worker) {
    if !core.get_config().task_types.enable_workflows {
        return;
    }
    loop {
        let activation = match core.poll_workflow_activation().await {
            Ok(activation) => activation,
            Err(PollError::ShutDown) => return,
            Err(_) => continue,
        };
        let completion = match activation.is_only_eviction() {
            true => WorkflowActivationCompletion::empty(activation.run_id),
            false => WorkflowActivationCompletion::fail(
                activation.run_id,
                Failure::application_failure(SHUTTING_DOWN.into(), false),
                None,
            ),
        };
        let _ = core.complete_workflow_activation(completion).await;
    }
}

async fn drain_unpolled_activities(core: &Worker, detached: bool) {
    let task_types = &core.get_config().task_types;
    if !task_types.enable_remote_activities && !task_types.enable_local_activities {
        return;
    }
    loop {
        let task = match core.poll_activity_task().await {
            Ok(task) => task,
            Err(PollError::ShutDown) => return,
            Err(_) => continue,
        };
        let result = match task.variant {
            Some(activity_task::Variant::Start(start)) => {
                ActivityExecutionResult::fail(worker_shutdown_failure(detached && start.is_local))
            }
            Some(activity_task::Variant::Cancel(_)) => {
                ActivityExecutionResult::cancel_from_details(None)
            }
            None => continue,
        };
        let _ = core
            .complete_activity_task(ActivityTaskCompletion {
                task_token: task.task_token,
                result: Some(result),
            })
            .await;
    }
}

fn parse_api_key(data: &[u8]) -> Option<Option<String>> {
    if data.is_empty() {
        return Some(None);
    }
    let api_key = std::str::from_utf8(data).ok()?;
    validate_api_key(api_key).ok()?;
    Some(Some(api_key.to_owned()))
}

unsafe fn submit(w: *mut TpbWorker, tag: u64, kind: i32, body: impl FnOnce(&TpbWorker)) {
    guard(
        |_| (),
        || {
            let Some(worker) = (unsafe { object(w) }) else {
                return;
            };
            guard(
                |message| worker.queue.push_error(tag, kind, message),
                || body(worker),
            )
        },
    )
}

fn new_worker(rt: &TpbRuntime, config: &[u8]) -> Result<TpbWorker, String> {
    let (connection_key, connection, config) = WorkerJson::parse_with_connection(config)?;
    let worker_config = config.worker_config()?;
    let worker = rt.queue.handle.block_on(async {
        let cached = rt.connections.lock().await.get(&connection_key).cloned();
        let connection = match cached {
            Some(connection) => connection,
            None => {
                let options =
                    connection.options(rt.core.telemetry().get_temporal_metric_meter())?;
                let limit = options
                    .connect_timeout
                    .ok_or("Missing connection timeout")?;
                let connected = before(
                    tokio::time::Instant::now() + limit,
                    Connection::connect(options),
                )
                .await
                .ok_or(CONNECTION_TIMEOUT)?
                .map_err(|e| format!("Connection failed: {e}"))?;
                rt.connections
                    .lock()
                    .await
                    .entry(connection_key)
                    .or_insert(connected)
                    .clone()
            }
        };
        let workers = connection.workers();
        let worker = temporalio_sdk_core::init_worker(&rt.core, worker_config, connection)
            .map_err(|e| format!("Worker start failed: {e}"))?;
        let key = worker.worker_instance_key();
        let reason = match AssertUnwindSafe(worker.validate()).catch_unwind().await {
            Ok(Ok(_)) => return Ok::<_, String>(worker),
            Ok(Err(e)) => e.to_string(),
            Err(panic) => panic_message(panic),
        };
        let cleanup = AssertUnwindSafe(async move {
            worker.initiate_shutdown();
            drain_unpolled_activities(&worker, false).await;
            let shutdown = shutdown_result(&worker).await;
            cleaned_up(shutdown, worker).await
        })
        .catch_unwind()
        .await
        .unwrap_or_else(|panic| Err(panic_message(panic)));
        let validation = format!("Worker validation failed: {reason}");
        Err(match cleanup {
            Ok(()) => validation,
            Err(cleanup) => {
                let _ = workers.unregister_slot_provider(key);
                let _ = workers.finalize_unregister(key);
                format!("{validation}\n{cleanup}")
            }
        })
    })?;
    Ok(TpbWorker::new(worker, rt.queue.clone()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_worker_new(
    rt: *mut TpbRuntime,
    config: *const c_char,
    config_len: usize,
    err: *mut *mut u8,
    err_len: *mut usize,
) -> *mut TpbWorker {
    unsafe {
        construct(err, err_len, || {
            new_worker(required(rt, "runtime")?, bytes(config, config_len)?)
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_poll_workflow_activation(w: *mut TpbWorker, tag: u64) {
    unsafe {
        submit(w, tag, KIND_WORKFLOW_ACTIVATION, |w| {
            w.poll(tag, KIND_WORKFLOW_ACTIVATION, |core| {
                core.poll_workflow_activation().boxed()
            })
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_poll_activity_task(w: *mut TpbWorker, tag: u64) {
    unsafe {
        submit(w, tag, KIND_ACTIVITY_TASK, |w| {
            w.activities_polled.store(true, Ordering::Release);
            w.poll(tag, KIND_ACTIVITY_TASK, |core| {
                core.poll_activity_task().boxed()
            })
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_complete_workflow_activation(
    w: *mut TpbWorker,
    tag: u64,
    data: *const c_char,
    len: usize,
) {
    unsafe {
        submit(w, tag, KIND_WORKFLOW_COMPLETED, |w| {
            w.complete(
                tag,
                KIND_WORKFLOW_COMPLETED,
                bytes(data, len),
                |core, completion: WorkflowActivationCompletion| {
                    core.complete_workflow_activation(completion).boxed()
                },
            )
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_complete_activity_task(
    w: *mut TpbWorker,
    tag: u64,
    data: *const c_char,
    len: usize,
) {
    unsafe {
        submit(w, tag, KIND_ACTIVITY_COMPLETED, |w| {
            w.complete(
                tag,
                KIND_ACTIVITY_COMPLETED,
                bytes(data, len),
                |core, completion: ActivityTaskCompletion| {
                    core.complete_activity_task(completion).boxed()
                },
            )
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_record_activity_heartbeat(
    w: *mut TpbWorker,
    data: *const c_char,
    len: usize,
) -> i32 {
    unsafe {
        call(w, CALL_FAILED, |w| {
            let Some(heartbeat) = bytes(data, len)
                .ok()
                .and_then(|data| ActivityHeartbeat::decode(data).ok())
            else {
                return CALL_FAILED;
            };
            w.call(|core| core.record_activity_heartbeat(heartbeat))
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_worker_set_api_key(
    w: *mut TpbWorker,
    api_key: *const c_char,
    len: usize,
) -> i32 {
    unsafe {
        call(w, CALL_FAILED, |w| {
            match bytes(api_key, len).ok().and_then(parse_api_key) {
                Some(api_key) => w.set_api_key(api_key),
                None => CALL_FAILED,
            }
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_worker_initiate_shutdown(w: *mut TpbWorker) -> i32 {
    unsafe { call(w, CALL_FAILED, TpbWorker::initiate_shutdown) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_worker_finalize_shutdown(w: *mut TpbWorker, tag: u64) {
    unsafe {
        submit(w, tag, KIND_SHUTDOWN_FINALIZED, |w| {
            let Some(finalize) = w.claim_finalize(false) else {
                return w
                    .queue
                    .push_error(tag, KIND_SHUTDOWN_FINALIZED, FINALIZED.into());
            };
            w.queue
                .spawn(tag, KIND_SHUTDOWN_FINALIZED, error_status, async move {
                    match finalize.await {
                        Ok(()) => (STATUS_OK, Vec::new()),
                        Err(message) => error_status(message),
                    }
                });
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_worker_free(w: *mut TpbWorker) {
    unsafe { release(w) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::{STATUS_ERROR, STATUS_SHUTDOWN};
    use crate::testing::{
        Authorizations, Checked, GRPC_OK, events, grpc_server, grpc_server_seeing_authorizations,
        grpc_server_with, only, pending_events, release, replayer, runtime, start_worker,
        worker_json,
    };
    use std::{
        sync::PoisonError,
        time::{Duration, Instant},
    };
    use temporalio_common::protos::coresdk::{
        workflow_activation::{WorkflowActivation, workflow_activation_job},
        workflow_completion::{Success, workflow_activation_completion::Status},
    };

    const GRPC_NOT_FOUND: &str = "5";

    fn text(data: &[u8]) -> String {
        String::from_utf8_lossy(data).into_owned()
    }

    fn last_poll_sends(authorizations: &Authorizations, expected: Option<&str>) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let last = authorizations
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if last.as_ref().map(Option::as_deref) == Some(expected) {
                return true;
            }
            drop(last);
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    fn set_api_key(w: *mut TpbWorker, api_key: &str) -> i32 {
        unsafe { tpb_worker_set_api_key(w, api_key.as_ptr().cast(), api_key.len()) }
    }

    #[test]
    fn polls_send_the_api_key_set_at_run_time() -> Checked {
        let rt = runtime();
        let (server, authorizations) = grpc_server_seeing_authorizations()?;
        let mut json = worker_json(&server);
        json["connection"]["api_key"] = "old".into();
        let w = start_worker(rt, &json)?;
        unsafe { tpb_poll_workflow_activation(w, 20) };
        assert!(last_poll_sends(&authorizations, Some("Bearer old")));

        assert_eq!(set_api_key(w, "new"), CALL_OK);
        assert!(last_poll_sends(&authorizations, Some("Bearer new")));

        assert_eq!(set_api_key(w, ""), CALL_OK);
        assert!(last_poll_sends(&authorizations, None));

        unsafe { tpb_worker_finalize_shutdown(w, 10) };
        assert_eq!(
            events(rt, 1),
            vec![(20, KIND_WORKFLOW_ACTIVATION, STATUS_SHUTDOWN, vec![])]
        );
        assert_eq!(
            events(rt, 1),
            vec![(10, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![])]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn replayer_has_no_connection_for_an_api_key() -> Checked {
        let rt = runtime();
        let w = replayer(rt, false)?;

        assert_eq!(set_api_key(w, "key"), CALL_FAILED);
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn failed_validation_does_not_keep_the_task_queue_registered() -> Checked {
        let rt = runtime();
        let server = grpc_server_with(|path| match path.ends_with("/DescribeNamespace") {
            true => GRPC_NOT_FOUND,
            false => GRPC_OK,
        })?;

        for _ in 0..2 {
            let error = start_worker(rt, &worker_json(&server)).err();
            assert!(
                error
                    .as_deref()
                    .is_some_and(|e| e.starts_with("Worker validation failed: ")),
                "{error:?}"
            );
        }
        release(rt);
        Ok(())
    }

    #[test]
    fn null_runtime_is_an_error() {
        let error = start_worker(std::ptr::null_mut(), &worker_json("http://127.0.0.1:1"));

        assert_eq!(error, Err("The runtime pointer is null".to_owned()));
    }

    #[test]
    fn calls_on_a_null_worker_fail() {
        let null = std::ptr::null_mut();
        unsafe {
            tpb_poll_workflow_activation(null, 1);
            tpb_poll_activity_task(null, 2);
            tpb_complete_workflow_activation(null, 3, std::ptr::null(), 0);
            tpb_complete_activity_task(null, 4, std::ptr::null(), 0);
            assert_eq!(
                tpb_record_activity_heartbeat(null, std::ptr::null(), 0),
                CALL_FAILED
            );
            assert_eq!(tpb_worker_initiate_shutdown(null), CALL_FAILED);
            assert_eq!(set_api_key(null, "key"), CALL_FAILED);
            tpb_worker_finalize_shutdown(null, 5);
            tpb_worker_free(null);
        }
    }

    #[test]
    fn freeing_an_unfinalized_worker_releases_its_task_queue() -> Checked {
        let rt = runtime();
        let server = grpc_server()?;
        unsafe { tpb_worker_free(start_worker(rt, &worker_json(&server))?) };

        let w = start_worker(rt, &worker_json(&server))?;

        unsafe { tpb_worker_finalize_shutdown(w, 1) };
        assert_eq!(
            events(rt, 1),
            vec![(1, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![])]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn workers_with_the_same_connection_share_one_connection() -> Checked {
        let rt = runtime();
        let server = grpc_server()?;
        let first = start_worker(rt, &worker_json(&server))?;
        let mut another_queue = worker_json(&server);
        another_queue["task_queue"] = "another".into();
        let second = start_worker(rt, &another_queue)?;

        assert_eq!(
            unsafe { &*rt }.connections.try_lock().map(|c| c.len()).ok(),
            Some(1)
        );
        unsafe {
            tpb_worker_finalize_shutdown(first, 1);
            tpb_worker_finalize_shutdown(second, 2);
        }
        assert_eq!(
            events(rt, 2),
            vec![
                (1, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![]),
                (2, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![]),
            ]
        );
        unsafe {
            tpb_worker_free(first);
            tpb_worker_free(second);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn concurrent_workers_for_one_task_queue_share_the_connection() -> Checked {
        let rt = runtime();
        let server = grpc_server()?;
        let runtime_address = rt as usize;
        let start = std::sync::Barrier::new(2);

        let created: Vec<Result<usize, String>> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..2)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        start_worker(runtime_address as *mut TpbRuntime, &worker_json(&server))
                            .map(|w| w as usize)
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().unwrap_or(Err("panicked".into())))
                .collect()
        });

        let errors: Vec<&String> = created.iter().filter_map(|w| w.as_ref().err()).collect();
        assert!(
            errors.len() == 1 && errors[0].contains("Registration of multiple workers"),
            "{created:?}"
        );
        for w in created.into_iter().flatten() {
            unsafe { tpb_worker_free(w as *mut TpbWorker) };
        }
        release(rt);
        Ok(())
    }

    #[test]
    fn replayer_polls_and_completes_workflow_activations() -> Checked {
        let rt = runtime();
        let w = replayer(rt, true)?;

        unsafe { tpb_poll_workflow_activation(w, 1) };
        let [(tag, kind, status, activation)] = only(events(rt, 1))?;
        assert_eq!(
            (tag, kind, status),
            (1, KIND_WORKFLOW_ACTIVATION, STATUS_OK)
        );
        let activation = WorkflowActivation::decode(&activation[..])?;
        assert!(activation.jobs.iter().any(|job| matches!(
            job.variant,
            Some(workflow_activation_job::Variant::InitializeWorkflow(_))
        )));
        let run_id = activation.run_id;
        assert_eq!(run_id, "run");

        let completion = WorkflowActivationCompletion {
            run_id,
            status: Some(Status::Successful(Success::default())),
            ..Default::default()
        }
        .encode_to_vec();
        let undecodable = b"\xff";
        unsafe {
            tpb_complete_workflow_activation(w, 2, completion.as_ptr().cast(), completion.len());
            tpb_complete_workflow_activation(w, 3, undecodable.as_ptr().cast(), 1);
        }
        let [(tag, kind, status, error)] = only(events(rt, 1))?;
        assert_eq!(
            (tag, kind, status),
            (3, KIND_WORKFLOW_COMPLETED, STATUS_ERROR)
        );
        assert!(text(&error).starts_with("Decode failure: "));
        assert_eq!(pending_events(rt), 0);
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn replayer_has_no_activities_but_accepts_heartbeats() -> Checked {
        let rt = runtime();
        let w = replayer(rt, false)?;
        let completion = ActivityTaskCompletion {
            task_token: vec![1],
            result: Some(ActivityExecutionResult::ok(Default::default())),
        }
        .encode_to_vec();
        let heartbeat = ActivityHeartbeat {
            task_token: vec![1],
            details: vec![],
        }
        .encode_to_vec();
        let undecodable = b"\xff";

        unsafe {
            tpb_poll_activity_task(w, 1);
            tpb_complete_activity_task(w, 2, completion.as_ptr().cast(), completion.len());
            assert_eq!(
                tpb_record_activity_heartbeat(w, heartbeat.as_ptr().cast(), heartbeat.len()),
                CALL_OK
            );
            assert_eq!(
                tpb_record_activity_heartbeat(w, undecodable.as_ptr().cast(), 1),
                CALL_FAILED
            );
        }

        let [poll, (tag, kind, status, error)] = only(events(rt, 2))?;
        assert_eq!(poll, (1, KIND_ACTIVITY_TASK, STATUS_SHUTDOWN, vec![]));
        assert_eq!(
            (tag, kind, status),
            (2, KIND_ACTIVITY_COMPLETED, STATUS_ERROR)
        );
        assert_eq!(text(&error), "Activities are not enabled on this worker");
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn calls_fail_while_finalize_holds_the_worker_and_shutdown_is_idempotent() -> Checked {
        let rt = runtime();
        let w = replayer(rt, false)?;
        let held = unsafe { &*w }.worker.clone().try_write_owned()?;
        assert_eq!(
            unsafe { tpb_record_activity_heartbeat(w, std::ptr::null(), 0) },
            CALL_FAILED
        );
        assert_eq!(unsafe { tpb_worker_initiate_shutdown(w) }, CALL_FAILED);
        assert_eq!(set_api_key(w, "key"), CALL_FAILED);
        drop(held);
        assert_eq!(unsafe { tpb_worker_initiate_shutdown(w) }, CALL_OK);
        assert_eq!(unsafe { tpb_worker_initiate_shutdown(w) }, CALL_OK);

        unsafe { tpb_worker_finalize_shutdown(w, 1) };
        assert_eq!(
            events(rt, 1),
            vec![(1, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![])]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn finalized_worker_and_panicking_task_report_error_events() {
        let rt = runtime();
        let queue = unsafe { &*rt }.queue.clone();
        let w = Box::into_raw(Box::new(TpbWorker {
            worker: Arc::new(RwLock::new(None)),
            shutdown_initiated: AtomicBool::new(false),
            finalize_claimed: AtomicBool::new(false),
            activities_polled: AtomicBool::new(false),
            queue: queue.clone(),
        }));
        unsafe {
            tpb_poll_workflow_activation(w, 1);
            tpb_complete_activity_task(w, 2, std::ptr::null(), 0);
            tpb_worker_finalize_shutdown(w, 3);
            assert_eq!(tpb_worker_initiate_shutdown(w), CALL_FAILED);
            assert_eq!(set_api_key(w, "key"), CALL_FAILED);
            assert_eq!(
                tpb_record_activity_heartbeat(w, std::ptr::null(), 0),
                CALL_FAILED
            );
        }
        queue.spawn(4, KIND_ACTIVITY_TASK, error_status, async {
            panic!("boom")
        });

        let finalized = FINALIZED.as_bytes().to_vec();
        assert_eq!(
            events(rt, 4),
            vec![
                (1, KIND_WORKFLOW_ACTIVATION, STATUS_ERROR, finalized.clone()),
                (2, KIND_ACTIVITY_COMPLETED, STATUS_ERROR, finalized.clone()),
                (3, KIND_SHUTDOWN_FINALIZED, STATUS_ERROR, finalized),
                (
                    4,
                    KIND_ACTIVITY_TASK,
                    STATUS_ERROR,
                    b"Panic in temporal-php-bridge: boom".to_vec()
                ),
            ]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
    }

    #[test]
    fn finalize_accepts_the_completion_of_an_outstanding_activation() -> Checked {
        let rt = runtime();
        let w = replayer(rt, true)?;
        unsafe { tpb_poll_workflow_activation(w, 1) };
        let [(_, kind, status, activation)] = only(events(rt, 1))?;
        assert_eq!((kind, status), (KIND_WORKFLOW_ACTIVATION, STATUS_OK));

        unsafe { tpb_worker_finalize_shutdown(w, 2) };
        assert_eq!(pending_events(rt), 0);

        let mut next = activation;
        let mut tag = 3;
        loop {
            let completion = WorkflowActivationCompletion {
                run_id: WorkflowActivation::decode(&next[..])?.run_id,
                status: Some(Status::Successful(Success::default())),
                ..Default::default()
            }
            .encode_to_vec();
            unsafe {
                tpb_complete_workflow_activation(
                    w,
                    tag,
                    completion.as_ptr().cast(),
                    completion.len(),
                );
                tpb_poll_workflow_activation(w, tag + 1);
            }
            let [(polled, kind, status, data)] = only(events(rt, 1))?;
            assert_eq!((polled, kind), (tag + 1, KIND_WORKFLOW_ACTIVATION));
            if status == STATUS_SHUTDOWN {
                break;
            }
            assert_eq!(status, STATUS_OK);
            next = data;
            tag += 2;
        }
        assert_eq!(
            events(rt, 1),
            vec![(2, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![])]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn failed_validation_of_an_activity_worker_returns_the_error() -> Checked {
        let rt = runtime();
        let server = grpc_server_with(|path| match path.ends_with("/DescribeNamespace") {
            true => GRPC_NOT_FOUND,
            false => GRPC_OK,
        })?;
        let mut json = worker_json(&server);
        json["remote_activities"] = true.into();
        let runtime_address = rt as usize;
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(start_worker(runtime_address as *mut TpbRuntime, &json).err());
        });

        let error = receiver.recv_timeout(Duration::from_secs(10))?;

        assert!(
            error
                .as_deref()
                .is_some_and(|e| e.starts_with("Worker validation failed: ")),
            "{error:?}"
        );
        release(rt);
        Ok(())
    }

    #[test]
    fn finalize_of_an_activity_worker_that_was_never_polled_completes() -> Checked {
        let rt = runtime();
        let mut json = worker_json(&grpc_server()?);
        json["remote_activities"] = true.into();
        let w = start_worker(rt, &json)?;

        unsafe { tpb_worker_finalize_shutdown(w, 1) };

        assert_eq!(
            events(rt, 1),
            vec![(1, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![])]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }
}
