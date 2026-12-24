use crate::model::{Positions, senders};
use crate::value::parse_value;
use serde_json::Value;
use std::collections::HashMap;

pub(super) fn commands(
    state: &Value,
    run_id: &str,
    command_ids: &mut Vec<(usize, String)>,
    targets: &mut Vec<(usize, u64)>,
    updates: Option<&HashMap<String, String>>,
    positions: &Positions,
    sent: &mut Vec<Option<Vec<String>>>,
) -> Vec<String> {
    let mut result = vec![];
    for group in state["commands"].as_array().into_iter().flatten() {
        for command in group.as_array().into_iter().flatten() {
            let kind = command["command"].as_str().unwrap_or_default();
            match kind {
                "ExecuteActivity" => {
                    command_ids.push((result.len(), command["activityId"].as_str().unwrap_or_default().into()));
                    result.push(named(kind, &command["name"]));
                }
                "ExecuteChildWorkflow" if is_sent(operation(state, command["id"].as_u64().unwrap_or_default())) => {
                    if let Some(id) = command["workflowId"].as_str() {
                        command_ids.push((result.len(), id.into()));
                    } else if let Some(number) = command["childNumber"].as_u64() {
                        command_ids.push((result.len(), format!("{run_id}_{number}")));
                    }
                    result.push(named(kind, &command["name"]));
                }
                "SignalExternalWorkflow" => {
                    match command["workflow"].as_str() {
                        Some(workflow) => command_ids.push((result.len(), workflow.into())),
                        None => targets.push((result.len(), command["child"].as_u64().unwrap_or_default())),
                    }
                    result.push(named(kind, &command["name"]));
                }
                "NewTimer" | "ContinueAsNew" => result.push(kind.into()),
                "SideEffect" => result.push("RecordMarker SideEffect".into()),
                "ExecuteLocalActivity" => result.push("RecordMarker LocalActivity".into()),
                "UpsertWorkflowSearchAttributes" | "UpsertWorkflowTypedSearchAttributes" => result.push("UpsertSearchAttributes".into()),
                "UpdateValidated" | "UpdateCompleted" => {
                    if let Some(updates) = updates {
                        let key = command["update"].as_str().unwrap_or_default();
                        let id = updates.get(key).map_or(key, String::as_str);
                        let action = match kind {
                            "UpdateCompleted" => "UpdateCompleted",
                            _ if command.get("failure").is_some() => "UpdateRejected",
                            _ => "UpdateAccepted",
                        };
                        result.push(format!("{action} {id}"));
                    }
                }
                "CompleteWorkflow" => result.push(
                    match command["failure"]["class"].as_str() {
                        Some("CanceledFailure") => "CancelWorkflow",
                        Some(_) => "FailWorkflow",
                        None => "CompleteWorkflow",
                    }
                    .into(),
                ),
                "Cancel" => {
                    for id in command["ids"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                        let cancelled = operation(state, id);
                        let kind = match cancelled["kind"].as_str().filter(|_| is_sent(cancelled)) {
                            Some("activity") => "CancelActivity",
                            Some("timer") => "CancelTimer",
                            Some("child") => "RequestCancelExternalWorkflow",
                            _ => continue,
                        };
                        targets.push((result.len(), id));
                        result.push(kind.into());
                    }
                }
                _ => {}
            }
            sent.resize(result.len(), senders(command, positions).cloned());
        }
    }
    result
}

pub(super) fn named(kind: &str, name: &Value) -> String {
    let name = name.as_str().unwrap_or_default();
    let name = match kind {
        "ExecuteActivity" | "ExecuteChildWorkflow" if !name.ends_with('.') => name.rsplit('.').next().unwrap_or_default(),
        _ => name,
    };
    format!("{kind} {name}")
}

pub(super) fn operation(state: &Value, id: u64) -> &Value {
    let operations = &state["operations"];
    match operations {
        Value::Array(items) if id > 0 => items.get(id as usize - 1).unwrap_or(&Value::Null),
        Value::Object(_) => &operations[id.to_string()],
        _ => &Value::Null,
    }
}

pub(super) fn operation_ids(state: &Value) -> Vec<u64> {
    let mut ids: Vec<u64> = match &state["operations"] {
        Value::Array(items) => (1..=items.len() as u64).collect(),
        Value::Object(items) => items.keys().filter_map(|id| id.parse().ok()).collect(),
        _ => vec![],
    };
    ids.retain(|id| is_sent(operation(state, *id)));
    ids.sort_unstable();

    ids
}

fn is_sent(operation: &Value) -> bool {
    !matches!(operation["kind"].as_str(), Some("child" | "childStart")) || operation["status"] != "cancelled"
}

pub(super) fn model_state(step: &Value) -> Value {
    parse_value(step["state"]["state"].as_str().unwrap_or_default())
}
