use super::compare::invalid_trace;
use crate::error::Result;
use crate::model::{Positions, senders};
use crate::parse_value;
use serde_json::{Value, json};

pub(super) fn difference(report: &Value, open_finished: Option<bool>, (earlier_positions, later_positions): (&Positions, &Positions)) -> Result<Value> {
    let mut tasks = vec![];
    let mut message = None;
    for entry in report["trace"].as_array().ok_or_else(invalid_trace)?.iter().skip(1) {
        let state = &entry["state"];
        let batch = parse_value(state["batch"].as_str().ok_or_else(invalid_trace)?);
        if batch[0]["event"] == "lost" {
            continue;
        }
        let earlier = parse_value(state["a"].as_str().ok_or_else(invalid_trace)?);
        let later = parse_value(state["b"].as_str().ok_or_else(invalid_trace)?);
        if let Some(id) = later["unsupportedVersion"][0].as_str() {
            let version = &later["unsupportedVersion"][1];
            message = Some(format!("The new version does not support the version {version} of the change {id}."));
        }
        if later["status"] == "stuck" && message.is_none() {
            message = Some(stopped(&later["result"], tasks.len() + 1));
        }
        if let (Some(old @ ("completed" | "continued")), Some(new @ ("completed" | "continued" | "failed" | "cancelled"))) =
            (earlier["status"].as_str(), later["status"].as_str())
            && old != new
            && message.is_none()
        {
            message = Some(format!("The old run ends with status {old} and the new run ends with status {new} in workflow task {}.", tasks.len() + 1));
        }
        let show_numbers = earlier["childSequence"] != later["childSequence"] && earlier["childSequence"] != 0 && later["childSequence"] != 0;
        tasks.push(json!({
            "batch": batch,
            "earlier": commands(&earlier, earlier_positions, show_numbers),
            "later": commands(&later, later_positions, show_numbers)
        }));
    }
    let mut message = message.unwrap_or_else(|| format!("The new version sends other commands in the workflow task {}.", tasks.len()));
    if let Some(finished) = open_finished {
        let open = if finished { "No run that is open differs." } else { "The search did not finish for open runs." };
        message.push_str(&format!(" The difference is in the task that closes the old run. {open} The Go replayer rejects the closed history."));
    }
    Ok(json!({"compatible": false, "tasks": tasks, "message": message}))
}

fn commands(state: &Value, positions: &Positions, show_numbers: bool) -> Vec<Value> {
    let operations: Vec<_> = match &state["operations"] {
        Value::Array(items) => items.iter().enumerate().map(|(i, op)| (i + 1, op)).collect(),
        Value::Object(items) => items.iter().map(|(id, op)| (id.parse::<usize>().unwrap(), op)).collect(),
        _ => vec![],
    };
    let position = |id: &Value| operations.iter().filter(|(i, _)| *i <= id.as_u64().unwrap() as usize).count();
    let mut keys = vec![];
    for group in state["commands"].as_array().into_iter().flatten() {
        for command in group.as_array().into_iter().flatten() {
            let kind = command["command"].as_str().unwrap_or_default();
            let at = |key: String| match senders(command, positions) {
                Some(sent) => json!({"command": key, "at": sent}),
                None => json!({"command": key}),
            };
            if kind == "Cancel" {
                for id in command["ids"].as_array().into_iter().flatten() {
                    let target = operations.iter().find(|(i, _)| id == *i).unwrap().1;
                    let operation = target["kind"].as_str().unwrap_or_default();
                    if operation == "nexusStart" || target["cancellation"] == "Abandon" {
                        continue;
                    }
                    let name = target["name"].as_str().unwrap_or_default();
                    let mut key = format!("Cancel {operation} {name}").trim_end().to_string();
                    if operations.iter().filter(|(_, op)| op["kind"] == operation && op["name"] == name).count() > 1 {
                        key.push_str(&format!(" #{}", position(id)));
                    }
                    keys.push(json!({"command": key}));
                }
            } else if kind == "NewTimer" {
                if operations.iter().any(|(id, _)| command["id"] == *id) {
                    keys.push(at(kind.into()));
                }
            } else if kind == "SignalExternalWorkflow" {
                let target = command["workflow"].as_str().map_or_else(|| format!("#{}", position(&command["child"])), Into::into);
                keys.push(at(format!("{kind} {} {target}", command["name"].as_str().unwrap())));
            } else if kind == "ExecuteNexusOperation" {
                keys.push(at(format!("{kind} {} {}", command["service"].as_str().unwrap(), command["name"].as_str().unwrap())));
            } else if show_numbers && let Some(number) = command["childNumber"].as_u64() {
                keys.push(at(format!("{kind} {} generated id #{number}", command["name"].as_str().unwrap())));
            } else if let Some(id) = command["activityId"].as_str().or_else(|| command["workflowId"].as_str()) {
                keys.push(at(format!("{kind} {} id {id}", command["name"].as_str().unwrap())));
            } else if !matches!(kind, "Ack" | "CompleteWorkflow" | "ContinueAsNew") {
                keys.push(at(match command["name"].as_str() {
                    Some(name) => format!("{kind} {name}"),
                    None => kind.to_string(),
                }));
            }
        }
    }
    keys
}

pub(super) fn stopped(error: &Value, task: usize) -> String {
    match (error["class"].as_str(), error["message"].as_str()) {
        (Some(class), Some(message)) => format!("The new version stops with the PHP error {class} in the workflow task {task}: {message}."),
        (Some(class), None) => format!("The new version stops with the PHP error {class} in the workflow task {task}."),
        _ => format!("The new version stops with the RoadRunner error undefined response in the workflow task {task}."),
    }
}
