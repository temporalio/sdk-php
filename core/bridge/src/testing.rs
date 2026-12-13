use crate::ffi::{TpbEvent, tpb_bytes_free};
use crate::queue::tpb_next_events;
use crate::replay::tpb_replayer_new;
use crate::runtime::{TpbRuntime, tpb_runtime_new};
use crate::worker::{TpbWorker, tpb_worker_new};
use prost::{Message, bytes::Bytes};
use std::sync::{Arc, Mutex, PoisonError};
use temporalio_common::protos::temporal::api::{
    common::v1::WorkflowType,
    enums::v1::EventType,
    history::v1::{
        History, HistoryEvent, WorkflowExecutionStartedEventAttributes,
        WorkflowTaskStartedEventAttributes, history_event::Attributes,
    },
    taskqueue::v1::TaskQueue,
};
use tonic::codegen::http;

pub type Event = (u64, i32, i32, Vec<u8>);

pub type Checked = Result<(), Box<dyn std::error::Error>>;

pub const GRPC_OK: &str = "0";

pub fn only<const N: usize>(events: Vec<Event>) -> Result<[Event; N], String> {
    events
        .try_into()
        .map_err(|events| format!("expected {N} events, received {events:?}"))
}

pub fn view<'a>(data: *const u8, len: usize) -> &'a [u8] {
    unsafe { crate::ffi::bytes(data.cast(), len) }.unwrap_or_default()
}

pub fn release<T>(value: *mut T) {
    unsafe { crate::ffi::release(value) }
}

pub fn runtime() -> *mut TpbRuntime {
    let config = br#"{"threads":1,"log":"off"}"#;
    let rt = unsafe {
        tpb_runtime_new(
            config.as_ptr().cast(),
            config.len(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert!(!rt.is_null());
    rt
}

pub fn empty_events<const N: usize>() -> [TpbEvent; N] {
    std::array::from_fn(|_| TpbEvent {
        tag: 0,
        kind: 0,
        status: 0,
        data: std::ptr::null_mut(),
        len: 0,
    })
}

pub fn pending_events(rt: *mut TpbRuntime) -> usize {
    take_events(rt, 300, 1).len()
}

fn take_events(rt: *mut TpbRuntime, timeout_ms: u32, limit: usize) -> Vec<Event> {
    let mut buf: [TpbEvent; 8] = empty_events();
    let max = limit.min(buf.len());
    let taken = unsafe { tpb_next_events(rt, timeout_ms, buf.as_mut_ptr(), max) };
    assert!(taken <= max);
    buf[..taken]
        .iter()
        .map(|e| {
            let event = (e.tag, e.kind, e.status, view(e.data, e.len).to_vec());
            unsafe { tpb_bytes_free(e.data, e.len) };
            event
        })
        .collect()
}

pub fn events(rt: *mut TpbRuntime, count: usize) -> Vec<Event> {
    let mut events = Vec::new();
    while events.len() < count {
        let taken = take_events(rt, 5_000, count - events.len());
        assert!(
            !taken.is_empty(),
            "no event in 5 seconds, received {events:?}"
        );
        events.extend(taken);
    }
    events.sort();
    events
}

pub fn drain_events(rt: *mut TpbRuntime) -> Vec<Event> {
    let mut events = Vec::new();
    loop {
        let taken = take_events(rt, 0, usize::MAX);
        if taken.is_empty() {
            return events;
        }
        events.extend(taken);
    }
}

pub fn grpc_server() -> std::io::Result<String> {
    grpc_server_with(|_| GRPC_OK)
}

pub fn grpc_server_with(status: fn(&str) -> &'static str) -> std::io::Result<String> {
    serve(status, Authorizations::default())
}

pub type Authorizations = Arc<Mutex<Vec<Option<String>>>>;

pub fn grpc_server_seeing_authorizations() -> std::io::Result<(String, Authorizations)> {
    let authorizations = Authorizations::default();
    Ok((serve(|_| GRPC_OK, authorizations.clone())?, authorizations))
}

fn serve(
    status: fn(&str) -> &'static str,
    authorizations: Authorizations,
) -> std::io::Result<String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let address = format!("http://{}", listener.local_addr()?);
    std::thread::spawn(move || -> std::io::Result<()> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        rt.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener)?;
            loop {
                let (socket, _) = listener.accept().await?;
                tokio::spawn(answer(socket, status, authorizations.clone()));
            }
        })
    });
    Ok(address)
}

async fn answer(
    socket: tokio::net::TcpStream,
    status: fn(&str) -> &'static str,
    authorizations: Authorizations,
) {
    let Ok(mut connection) = h2::server::handshake(socket).await else {
        return;
    };
    while let Some(Ok((request, mut respond))) = connection.accept().await {
        let grpc_status = status(request.uri().path());
        if request.uri().path().ends_with("/PollWorkflowTaskQueue") {
            let authorization = request
                .headers()
                .get(http::header::AUTHORIZATION)
                .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
            authorizations
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(authorization);
        }
        let mut response = http::Response::new(());
        response.headers_mut().insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("application/grpc"),
        );
        let Ok(mut stream) = respond.send_response(response, false) else {
            continue;
        };
        let _ = stream.send_data(Bytes::from_static(&[0; 5]), false);
        let _ = stream.send_trailers(http::HeaderMap::from_iter([(
            http::HeaderName::from_static("grpc-status"),
            http::HeaderValue::from_static(grpc_status),
        )]));
    }
}

pub fn worker_json(target_url: &str) -> serde_json::Value {
    serde_json::json!({
        "connection": {
            "target_url": target_url,
            "client_name": "temporal-php-2",
            "client_version": "2.0.0",
            "identity": "1@host",
            "api_key": null,
            "tls": null,
            "connect_timeout_ms": 10000,
            "grpc_compression": "gzip",
        },
        "namespace": "default",
        "task_queue": "q",
        "workflows": true,
        "local_activities": true,
        "remote_activities": false,
        "deployment": null,
        "build_id": "",
        "graceful_shutdown_period_ms": 1500,
        "max_worker_activities_per_second": 2.5,
        "max_task_queue_activities_per_second": null,
        "max_cached_workflows": 10000,
        "max_outstanding_workflow_tasks": 100,
        "max_outstanding_activities": 1,
        "max_outstanding_local_activities": 1,
        "max_concurrent_workflow_task_polls": 8,
        "max_concurrent_activity_task_polls": 1,
        "nonsticky_to_sticky_poll_ratio": 0.5,
        "sticky_queue_schedule_to_start_timeout_ms": 5000,
        "nondeterminism_fails_workflow": false,
        "max_heartbeat_throttle_interval_ms": null,
        "disable_payload_error_limit": false,
        "poller_autoscaling": false,
    })
}

pub fn replay_config() -> String {
    let mut json = worker_json("");
    if let Some(fields) = json.as_object_mut() {
        fields.remove("connection");
    }
    json.to_string()
}

pub fn history(with_workflow_task: bool) -> Vec<u8> {
    let started = WorkflowExecutionStartedEventAttributes {
        workflow_type: Some(WorkflowType {
            name: "Replayed".into(),
        }),
        original_execution_run_id: "run".into(),
        task_queue: Some(TaskQueue {
            name: "q".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut events = vec![(
        EventType::WorkflowExecutionStarted,
        Attributes::WorkflowExecutionStartedEventAttributes(started),
    )];
    if with_workflow_task {
        events.push((
            EventType::WorkflowTaskScheduled,
            Attributes::WorkflowTaskScheduledEventAttributes(Default::default()),
        ));
        events.push((
            EventType::WorkflowTaskStarted,
            Attributes::WorkflowTaskStartedEventAttributes(WorkflowTaskStartedEventAttributes {
                scheduled_event_id: 2,
                ..Default::default()
            }),
        ));
    }
    History {
        events: (1..)
            .zip(events)
            .map(|(event_id, (event_type, attributes))| HistoryEvent {
                event_id,
                event_time: Some(
                    (std::time::UNIX_EPOCH + std::time::Duration::from_secs(event_id as u64))
                        .into(),
                ),
                event_type: event_type as i32,
                attributes: Some(attributes),
                ..Default::default()
            })
            .collect(),
    }
    .encode_to_vec()
}

pub fn new_replayer(
    rt: *mut TpbRuntime,
    config: &str,
    history: &[u8],
    workflow_id: &[u8],
) -> Result<*mut TpbWorker, String> {
    let (mut err, mut err_len) = (std::ptr::null_mut(), 0);
    let w = unsafe {
        tpb_replayer_new(
            rt,
            config.as_ptr().cast(),
            config.len(),
            history.as_ptr().cast(),
            history.len(),
            workflow_id.as_ptr().cast(),
            workflow_id.len(),
            &mut err,
            &mut err_len,
        )
    };
    created(w, err, err_len)
}

pub fn start_worker(
    rt: *mut TpbRuntime,
    json: &serde_json::Value,
) -> Result<*mut TpbWorker, String> {
    let config = json.to_string();
    let (mut err, mut err_len) = (std::ptr::null_mut(), 0);
    let w = unsafe {
        tpb_worker_new(
            rt,
            config.as_ptr().cast(),
            config.len(),
            &mut err,
            &mut err_len,
        )
    };
    created(w, err, err_len)
}

fn created<T>(object: *mut T, err: *mut u8, err_len: usize) -> Result<*mut T, String> {
    if !object.is_null() {
        return Ok(object);
    }
    let message = String::from_utf8_lossy(view(err, err_len)).into_owned();
    unsafe { tpb_bytes_free(err, err_len) };
    Err(message)
}

pub fn replayer(rt: *mut TpbRuntime, with_workflow_task: bool) -> Result<*mut TpbWorker, String> {
    new_replayer(rt, &replay_config(), &history(with_workflow_task), b"wf")
}
