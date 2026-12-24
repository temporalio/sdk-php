use super::commands::named;
use super::failures::{application, failure, wrapped};
use super::payloads::{decode, decoded, in_the_model, php};
use super::record::{event_type, lost, number, started};
use super::{Cancel, Reader};
use crate::api::given::CHILD_EXISTS;
use crate::error::{Error, Result};
use crate::options::{Arguments, ModelOptions};
use crate::tla;
use serde_json::{Value, json};
use std::slice;

impl Reader {
    pub(super) fn read(history: &Value, options: &mut ModelOptions) -> Result<std::result::Result<Self, Value>> {
        let mut reader = Self::default();
        let mut effects = vec![];
        let mut version = false;
        for event in history["events"].as_array().into_iter().flatten() {
            let id = number(&event["eventId"]);
            let Some(kind) = event["eventType"].as_str().map(event_type) else {
                return Err(Error::Project(format!("The history event {id} has no field eventType.")));
            };
            let attributes =
                event.as_object().and_then(|fields| fields.iter().find(|(name, _)| name.ends_with("EventAttributes"))).map_or(&Value::Null, |(_, value)| value);
            let payloads = |value: &Value| decode(value, id, &kind);
            let after_version = version;
            version = kind == "MarkerRecorded" && attributes["markerName"] == "Version";
            match kind.as_str() {
                "WorkflowExecutionStarted" => {
                    reader.run_id = attributes["originalExecutionRunId"].as_str().unwrap_or_default().into();
                    let arguments = payloads(&attributes["input"])?;
                    if options.arguments_omitted {
                        options.arguments = Arguments::List(arguments.clone());
                        options.arguments_omitted = false;
                    }
                    let start = match &options.arguments {
                        Arguments::List(list) if *list == arguments => json!({ "event": "start" }),
                        Arguments::Named(tuples) => match tuples.iter().find(|(_, list)| **list == arguments) {
                            Some((name, _)) => json!({ "event": "start", "arguments": name }),
                            None => return Ok(Err(started(id, &arguments))),
                        },
                        Arguments::List(_) => return Ok(Err(started(id, &arguments))),
                    };
                    reader.push(id, start, Value::Array(arguments));
                }
                "WorkflowTaskStarted" => {
                    reader.tasks += 1;
                    reader.start_task();
                }
                "WorkflowTaskCompleted" => {
                    reader.commands.push(vec![]);
                    for flag in attributes["sdkMetadata"]["langUsedFlags"].as_array().into_iter().flatten() {
                        if !matches!(flag.as_u64(), Some(1..=9)) {
                            return Err(Error::Project(format!("The history event {id} {kind} has an unknown SDK flag {flag}.")));
                        }
                        if flag == 3 {
                            reader.protocol_from.get_or_insert(reader.commands.len());
                        }
                    }
                }
                "MarkerRecorded" => {
                    let details = &attributes["details"];
                    let marker = attributes["markerName"].as_str().unwrap_or_default();
                    if !matches!(marker, "Version" | "MutableSideEffect") {
                        reader.command(id, format!("RecordMarker {marker}"));
                    }
                    if marker == "SideEffect" {
                        let ids = payloads(&details["side-effect-id"])?;
                        let effect = match ids.as_slice() {
                            [id] => id.as_u64(),
                            _ => None,
                        };
                        effects.push((reader.tasks, effect, id, payloads(&details["data"])?));
                    } else if marker == "Version" {
                        let changes = payloads(&details["change-id"])?;
                        let versions = payloads(&details["version"])?;
                        let ([Value::String(change)], [Value::Number(version)]) = (changes.as_slice(), versions.as_slice()) else {
                            return Err(Error::Project(format!("The history event {id} {kind} needs a change ID and a version.")));
                        };
                        if !version.is_i64() {
                            return Err(Error::Project(format!("The history event {id} {kind} needs an integer version.")));
                        }
                        reader.versions.push((reader.tasks, format!("({} :> {})", tla::string(change), tla::literal(&versions[0]))));
                    }
                }
                "UpsertWorkflowSearchAttributes" => {
                    let fields = attributes["searchAttributes"]["indexedFields"]
                        .as_object()
                        .filter(|fields| !fields.is_empty())
                        .ok_or_else(|| Error::Project(format!("The history event {id} {kind} has no search attributes.")))?;
                    if !after_version || !fields.contains_key("TemporalChangeVersion") {
                        reader.command(id, "UpsertSearchAttributes");
                    }
                }
                "WorkflowTaskScheduled" | "ExternalWorkflowExecutionCancelRequested" => {}
                "WorkflowExecutionCompleted" => reader.command(id, "CompleteWorkflow"),
                "WorkflowExecutionFailed" | "WorkflowExecutionCanceled" | "WorkflowExecutionTerminated" | "WorkflowExecutionTimedOut" => {
                    reader.free_end = Some(reader.commands.len());
                }
                "WorkflowExecutionContinuedAsNew" => reader.command(id, "ContinueAsNew"),
                "ActivityTaskScheduled" => {
                    let name = &attributes["activityType"]["name"];
                    reader.starts.insert(reader.next + 1, id.to_string());
                    reader.command_ids.insert(id, attributes["activityId"].as_str().unwrap_or_default().into());
                    reader.command(id, named("ExecuteActivity", name));
                    reader.schedule(id, kind, 1, name.as_str());
                }
                "StartChildWorkflowExecutionInitiated" => {
                    let name = &attributes["workflowType"]["name"];
                    let workflow_id = attributes["workflowId"].as_str().unwrap_or_default();
                    reader.starts.insert(reader.next + 1, workflow_id.into());
                    reader.command_ids.insert(id, workflow_id.into());
                    reader.command(id, named("ExecuteChildWorkflow", name));
                    reader.schedule(id, kind, 2, name.as_str());
                }
                "SignalExternalWorkflowExecutionInitiated" => {
                    if let Some(namespace) = attributes["namespace"].as_str() {
                        reader.signal_namespaces.insert(id, namespace.into());
                    }
                    let workflow_id = attributes["workflowExecution"]["workflowId"].as_str().unwrap_or_default();
                    reader.command_ids.insert(id, workflow_id.into());
                    reader.targets.insert(id, workflow_id.into());
                    reader.command(id, named("SignalExternalWorkflow", &attributes["signalName"]));
                    reader.schedule(id, kind, 1, None);
                }
                "TimerStarted" => {
                    reader.starts.insert(reader.next + 1, attributes["timerId"].as_str().unwrap_or_default().into());
                    reader.command(id, "NewTimer");
                    reader.schedule(id, kind, 1, None);
                }
                "TimerCanceled" => {
                    reader.targets.insert(id, attributes["timerId"].as_str().unwrap_or_default().into());
                    reader.command(id, "CancelTimer");
                }
                "RequestCancelExternalWorkflowExecutionInitiated" => {
                    reader.targets.insert(id, attributes["workflowExecution"]["workflowId"].as_str().unwrap_or_default().into());
                    reader.command(id, "RequestCancelExternalWorkflow");
                }
                "ActivityTaskCancelRequested" => {
                    reader.command(id, "CancelActivity");
                    let scheduled = number(&attributes["scheduledEventId"]);
                    reader.targets.insert(id, scheduled.to_string());
                    let operation = reader.operations.get(&scheduled).map_or(0, |(id, _)| *id);
                    reader.cancels.push(Cancel { scheduled, task: reader.tasks, operation, replies: vec![] });
                }
                "ActivityTaskStarted"
                | "ActivityTaskCompleted"
                | "ActivityTaskFailed"
                | "ActivityTaskTimedOut"
                | "ActivityTaskCanceled"
                | "TimerFired"
                | "ChildWorkflowExecutionStarted"
                | "ChildWorkflowExecutionCompleted"
                | "ChildWorkflowExecutionFailed"
                | "StartChildWorkflowExecutionFailed"
                | "ExternalWorkflowExecutionSignaled"
                | "SignalExternalWorkflowExecutionFailed" => {
                    let (field, expected) = match kind.as_str() {
                        "TimerFired" => ("startedEventId", "TimerStarted"),
                        "ExternalWorkflowExecutionSignaled" | "SignalExternalWorkflowExecutionFailed" => {
                            ("initiatedEventId", "SignalExternalWorkflowExecutionInitiated")
                        }
                        "StartChildWorkflowExecutionFailed"
                        | "ChildWorkflowExecutionStarted"
                        | "ChildWorkflowExecutionCompleted"
                        | "ChildWorkflowExecutionFailed" => ("initiatedEventId", "StartChildWorkflowExecutionInitiated"),
                        _ => ("scheduledEventId", "ActivityTaskScheduled"),
                    };
                    let scheduled = number(&attributes[field]);
                    let Some(&(operation, ref source)) = reader.operations.get(&scheduled) else {
                        let events: Vec<_> = reader.pending.events.iter().copied().chain([id]).collect();
                        let message = format!("The history event {id} {kind} refers to an operation that the workflow did not start.");
                        return Ok(Err(json!({ "conforms": false, "task": reader.tasks + 1, "events": events, "message": message })));
                    };
                    if source != expected {
                        let message = format!("The history event {id} {kind} refers to the operation of the event {scheduled} {source}.");
                        return Ok(Err(json!({ "conforms": false, "task": reader.tasks + 1, "events": [id], "message": message })));
                    }
                    if kind == "ActivityTaskStarted" {
                        let attempt = attributes["attempt"].as_u64().unwrap_or(1);
                        if attempt > i32::MAX as u64 {
                            return Err(Error::Project(format!(
                                "The history event {id} {kind} has the attempt {attempt}, which is larger than {}, the largest value of the field attempt.",
                                i32::MAX
                            )));
                        }
                        for _ in 1..attempt.min((options.lost_attempts as u64).saturating_add(2)) {
                            reader.lost.push(lost(id, operation, reader.tasks + 1));
                        }
                        continue;
                    }
                    if let Some(cancel) = reader.cancels.iter_mut().find(|cancel| cancel.scheduled == scheduled) {
                        cancel.replies.push(id);
                    }
                    match kind.as_str() {
                        "ActivityTaskCompleted" | "ChildWorkflowExecutionCompleted" => {
                            let value = decoded(&attributes["result"], id, &kind)?.into_iter().next().unwrap_or(Value::Null);
                            if let Err(error) = in_the_model(slice::from_ref(&value), id, &kind) {
                                reader.outside_the_model.push((operation, error));
                            }
                            reader.reply(id, operation, Ok(value));
                        }
                        "ActivityTaskCanceled" => {
                            reader.reply(id, operation, Err(wrapped("ActivityFailure", json!({ "class": "CanceledFailure", "message": "", "previous": null }))))
                        }
                        "TimerFired" => reader.reply(id, operation, Ok(json!([]))),
                        "ChildWorkflowExecutionStarted" => reader.reply(id, operation + 1, Ok(Value::Null)),
                        "ExternalWorkflowExecutionSignaled" => reader.reply(id, operation, Ok(Value::Null)),
                        "SignalExternalWorkflowExecutionFailed" => reader.fail(id, operation, None, application("unknown external workflow execution")),
                        "StartChildWorkflowExecutionFailed" => {
                            reader.fail(id, operation, Some("ChildWorkflowFailure"), application(CHILD_EXISTS));
                            reader.fail(id, operation + 1, Some("ChildWorkflowFailure"), application(CHILD_EXISTS));
                        }
                        _ => {
                            let is_lost = attributes["retryState"] == "RETRY_STATE_MAXIMUM_ATTEMPTS_REACHED" && kind == "ActivityTaskTimedOut";
                            if is_lost {
                                reader.lost.push(lost(id, operation, reader.tasks + 1));
                            }
                            let class = if kind == "ChildWorkflowExecutionFailed" { "ChildWorkflowFailure" } else { "ActivityFailure" };
                            let mut failure = failure(id, &attributes["failure"])?;
                            failure.is_lost = is_lost;
                            reader.fail(id, operation, Some(class), failure);
                        }
                    }
                }
                "WorkflowExecutionSignaled" => {
                    let arguments = payloads(&attributes["input"])?;
                    let name = attributes["signalName"].as_str().unwrap_or_default();
                    reader.push(id, json!({ "event": "signal", "message": { name: arguments.iter().map(php).collect::<Vec<_>>() } }), Value::Array(arguments));
                }
                "WorkflowExecutionCancelRequested" => reader.push(id, json!({ "event": "cancel" }), Value::Null),
                "WorkflowExecutionUpdateCompleted" => {
                    if reader.protocol_from.is_some() {
                        reader.command(id, named("UpdateCompleted", &attributes["meta"]["updateId"]));
                    }
                }
                "WorkflowExecutionUpdateAccepted" => {
                    let update = &attributes["protocolInstanceId"];
                    if reader.protocol_from.is_some() {
                        reader.command(id, named("UpdateAccepted", update));
                    }
                    let input = &attributes["acceptedRequest"]["input"];
                    let arguments = payloads(&input["args"])?;
                    let name = input["name"].as_str().unwrap_or_default();
                    reader.current.events.push(id);
                    reader
                        .current
                        .batch
                        .push(json!({ "event": "update", "update": update, "message": { name: arguments.iter().map(php).collect::<Vec<_>>() } }));
                    reader.current.inputs.push(Value::Array(arguments));
                }
                _ => return Err(Error::Project(format!("The history event {id} {kind} is not supported."))),
            }
        }
        reader.start_task();
        effects.sort_by_key(|(task, effect, _, _)| (*task, *effect));
        for (task, effect, id, data) in effects {
            let expected = reader.effects.len() as u64 + 1;
            if effect != Some(expected) || data.len() != 1 {
                return Ok(Err(json!({
                    "conforms": false, "task": task, "events": [id],
                    "message": format!("The history event {id} must give the ID {expected} and the result of the side effect.")
                })));
            }
            reader.effects.push(tla::record(&[("value", tla::literal(&data[0]))]));
        }

        Ok(Ok(reader))
    }
}
