use crate::config::{WorkerJson, parse};
use crate::ffi::{bytes, construct, required};
use crate::runtime::TpbRuntime;
use crate::worker::TpbWorker;
use prost::Message;
use std::ffi::c_char;
use std::time::SystemTime;
use temporalio_common::protos::temporal::api::{
    enums::v1::EventType,
    history::v1::{History, history_event::Attributes},
};
use temporalio_sdk_core::replay::{HistoryForReplay, HistoryInfo, ReplayWorkerInput};

fn validated(history: &[u8]) -> Result<HistoryInfo, String> {
    let history = History::decode(history).map_err(|e| format!("Invalid history: {e}"))?;
    let has_task_queue = matches!(
        history
            .events
            .first()
            .filter(|event| event.event_type() == EventType::WorkflowExecutionStarted)
            .and_then(|event| event.attributes.as_ref()),
        Some(Attributes::WorkflowExecutionStartedEventAttributes(started)) if started.task_queue.is_some()
    );
    if history.events.is_empty() {
        return Err("Invalid replay history: History is empty!".into());
    }
    let mut scheduled = None;
    for (event, expected) in history.events.iter().zip(1_i64..) {
        if event.event_id != expected {
            return Err("Invalid replay history: non-contiguous event IDs".into());
        }
        match event.event_type() {
            EventType::WorkflowTaskScheduled => {
                if !matches!(
                    &event.attributes,
                    Some(Attributes::WorkflowTaskScheduledEventAttributes(_))
                ) {
                    return Err("Invalid replay history: invalid workflow task schedule".into());
                }
                scheduled = Some(expected);
            }
            EventType::WorkflowTaskStarted => {
                let started = matches!(
                    &event.attributes,
                    Some(Attributes::WorkflowTaskStartedEventAttributes(start))
                        if scheduled.take() == Some(start.scheduled_event_id)
                );
                let timed = event
                    .event_time
                    .is_some_and(|time| SystemTime::try_from(time).is_ok());
                if !started || !timed {
                    return Err("Invalid replay history: invalid workflow task start".into());
                }
            }
            _ if event.is_wft_closed_event() => scheduled = None,
            _ => {}
        }
    }
    if !has_task_queue {
        return Err("Invalid replay history: no task queue in execution started attributes".into());
    }
    HistoryInfo::new_from_history(&history, None)
        .map_err(|_| "Invalid replay history: invalid event sequence".into())
}

fn new_replayer(
    rt: &TpbRuntime,
    config: &[u8],
    history: &[u8],
    workflow_id: &[u8],
) -> Result<TpbWorker, String> {
    let config: WorkerJson = parse(config, "worker config")?;
    let history = validated(history)?;
    let workflow_id = std::str::from_utf8(workflow_id)
        .map_err(|e| format!("Invalid workflow ID: {e}"))?
        .to_owned();
    let input = ReplayWorkerInput::new(
        config.worker_config()?,
        futures_util::stream::iter([HistoryForReplay::new(history, workflow_id)]),
    );
    let worker = {
        let _guard = rt.queue.handle.enter();
        temporalio_sdk_core::init_replay_worker(input)
            .map_err(|e| format!("Replay worker start failed: {e}"))?
    };
    Ok(TpbWorker::new(worker, rt.queue.clone()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_replayer_new(
    rt: *mut TpbRuntime,
    config: *const c_char,
    config_len: usize,
    history: *const c_char,
    history_len: usize,
    workflow_id: *const c_char,
    workflow_id_len: usize,
    err: *mut *mut u8,
    err_len: *mut usize,
) -> *mut TpbWorker {
    unsafe {
        construct(err, err_len, || {
            new_replayer(
                required(rt, "runtime")?,
                bytes(config, config_len)?,
                bytes(history, history_len)?,
                bytes(workflow_id, workflow_id_len)?,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::EventType;
    use crate::ffi::{
        CALL_OK, KIND_SHUTDOWN_FINALIZED, KIND_WORKFLOW_ACTIVATION, STATUS_ERROR, STATUS_OK,
        STATUS_SHUTDOWN,
    };
    use crate::testing::{
        Checked, events, history, new_replayer, pending_events, release, replay_config, replayer,
        runtime,
    };
    use crate::worker::{
        tpb_poll_workflow_activation, tpb_worker_finalize_shutdown, tpb_worker_free,
        tpb_worker_initiate_shutdown,
    };
    use prost::Message;
    use temporalio_common::protos::temporal::api::history::v1::{
        History, WorkflowTaskTimedOutEventAttributes, history_event::Attributes,
    };

    #[test]
    fn finalize_shuts_down_a_replayer_with_a_poll_in_flight() -> Checked {
        let rt = runtime();
        let w = replayer(rt, false)?;
        unsafe { tpb_poll_workflow_activation(w, 20) };
        assert_eq!(pending_events(rt), 0);
        unsafe {
            tpb_worker_finalize_shutdown(w, 10);
            assert_eq!(tpb_worker_initiate_shutdown(w), CALL_OK);
        }
        assert_eq!(
            events(rt, 1),
            vec![(20, KIND_WORKFLOW_ACTIVATION, STATUS_SHUTDOWN, vec![])]
        );
        assert_eq!(
            events(rt, 1),
            vec![(10, KIND_SHUTDOWN_FINALIZED, STATUS_OK, vec![])]
        );
        unsafe { tpb_worker_finalize_shutdown(w, 3) };
        assert_eq!(
            events(rt, 1),
            vec![(
                3,
                KIND_SHUTDOWN_FINALIZED,
                STATUS_ERROR,
                b"Worker is already finalized".to_vec()
            )]
        );
        unsafe {
            tpb_worker_free(w);
            release(rt);
        }
        Ok(())
    }

    #[test]
    fn invalid_config_history_and_workflow_id_return_an_error() {
        let rt = runtime();
        let error = |config: &str, history: &[u8], workflow_id: &[u8]| {
            new_replayer(rt, config, history, workflow_id)
                .err()
                .unwrap_or_default()
        };

        assert!(error("{}", &history(false), b"wf").starts_with("Invalid worker config JSON: "));
        assert!(error(&replay_config(), b"\xff", b"wf").starts_with("Invalid history: "));
        assert!(
            error(&replay_config(), &history(false), b"\xff").starts_with("Invalid workflow ID: ")
        );
        release(rt);
    }

    #[test]
    fn history_that_core_cannot_replay_is_an_error() -> Checked {
        let rt = runtime();
        let error = |history: &[u8]| {
            new_replayer(rt, &replay_config(), history, b"wf")
                .err()
                .unwrap_or_default()
        };
        let mut without_task_queue = History::decode(history(false).as_slice())?;
        if let Some(Attributes::WorkflowExecutionStartedEventAttributes(started)) =
            without_task_queue
                .events
                .first_mut()
                .and_then(|event| event.attributes.as_mut())
        {
            started.task_queue = None;
        }

        assert_eq!(error(b""), "Invalid replay history: History is empty!");
        for scheduled_event_id in [0, 1, 3] {
            let mut broken = History::decode(history(true).as_slice())?;
            if let Some(Attributes::WorkflowTaskStartedEventAttributes(start)) =
                broken.events[2].attributes.as_mut()
            {
                start.scheduled_event_id = scheduled_event_id;
            }
            assert_eq!(
                error(&broken.encode_to_vec()),
                "Invalid replay history: invalid workflow task start"
            );
        }
        for attributes in [
            None,
            Some(Attributes::WorkflowTaskStartedEventAttributes(
                Default::default(),
            )),
        ] {
            let mut broken = History::decode(history(true).as_slice())?;
            broken.events[1].attributes = attributes;
            assert_eq!(
                error(&broken.encode_to_vec()),
                "Invalid replay history: invalid workflow task schedule"
            );
        }
        let mut restarted = History::decode(history(true).as_slice())?;
        let mut second_start = restarted.events[2].clone();
        second_start.event_id = 4;
        restarted.events.push(second_start);
        assert_eq!(
            error(&restarted.encode_to_vec()),
            "Invalid replay history: invalid workflow task start"
        );
        let mut timed_out = History::decode(history(true).as_slice())?;
        let mut timeout = timed_out.events[2].clone();
        timeout.event_type = EventType::WorkflowTaskTimedOut as i32;
        timeout.attributes = Some(Attributes::WorkflowTaskTimedOutEventAttributes(
            WorkflowTaskTimedOutEventAttributes {
                scheduled_event_id: 2,
                ..Default::default()
            },
        ));
        timed_out.events.insert(2, timeout);
        timed_out.events[3].event_id = 4;
        assert_eq!(
            error(&timed_out.encode_to_vec()),
            "Invalid replay history: invalid workflow task start"
        );
        let mut rescheduled_event = timed_out.events[1].clone();
        rescheduled_event.event_id = 4;
        timed_out.events.insert(3, rescheduled_event);
        timed_out.events[4].event_id = 5;
        if let Some(Attributes::WorkflowTaskStartedEventAttributes(start)) =
            timed_out.events[4].attributes.as_mut()
        {
            start.scheduled_event_id = 4;
        }
        assert_eq!(error(&timed_out.encode_to_vec()), "");
        let mut mislabeled = History::decode(history(false).as_slice())?;
        mislabeled.events[0].event_type = EventType::WorkflowExecutionSignaled as i32;
        assert_eq!(
            error(&mislabeled.encode_to_vec()),
            "Invalid replay history: no task queue in execution started attributes"
        );
        let mut untimed = History::decode(history(true).as_slice())?;
        untimed.events[2].event_time = None;
        assert_eq!(
            error(&untimed.encode_to_vec()),
            "Invalid replay history: invalid workflow task start"
        );
        for ids in [[2, 3, 4], [1, 3, 4], [1, 2, 2], [0, 1, 2]] {
            let mut gapped = History::decode(history(true).as_slice())?;
            for (event, id) in gapped.events.iter_mut().zip(ids) {
                event.event_id = id;
            }
            assert_eq!(
                error(&gapped.encode_to_vec()),
                "Invalid replay history: non-contiguous event IDs"
            );
        }
        assert_eq!(
            error(&without_task_queue.encode_to_vec()),
            "Invalid replay history: no task queue in execution started attributes"
        );
        release(rt);
        Ok(())
    }

    #[test]
    fn null_runtime_is_an_error() {
        let error = new_replayer(
            std::ptr::null_mut(),
            &replay_config(),
            &history(false),
            b"wf",
        );

        assert_eq!(error, Err("The runtime pointer is null".to_owned()));
    }
}
