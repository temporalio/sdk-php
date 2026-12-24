use super::Positions;
use super::files::write_start_values;
use super::trace::{sorted, trace_commands, trace_events};
use crate::compiler::position_key;
use crate::options::Arguments;
use crate::report::plain;
use crate::value::parse_value;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Step {
    pub status: Value,
    #[serde(deserialize_with = "trace_events")]
    pub events: Value,
    #[serde(deserialize_with = "trace_commands")]
    pub commands: Value,
}

pub(super) fn steps(trace: &[Value], positions: &Positions, start_values: Option<&Arguments>) -> Vec<Step> {
    let step = |entry: &Value| {
        let mut state = parse_value(entry["state"]["state"].as_str().unwrap_or_default());
        let commands = state["commands"].as_array().map_or(vec![], |frames| {
            frames.iter().flat_map(|frame| frame.as_array().cloned().unwrap_or_default()).map(|command| located(php_values(command), positions)).collect()
        });
        let mut events = parse_value(entry["state"]["batch"].as_str().unwrap_or_default());
        if let Some(arguments) = start_values {
            write_start_values(&mut events, arguments);
        }
        for event in events.as_array_mut().into_iter().flatten().filter(|event| event["event"] == "reply") {
            for field in ["value", "error"] {
                if let Some(reply) = event.get_mut(field) {
                    *reply = unwrapped(reply.take());
                }
            }
        }
        let events = events.as_array().map_or(Value::Null, |events| events.iter().cloned().map(php_values).collect());
        Step { status: state["status"].take(), events: sorted(events), commands: sorted(Value::Array(commands)) }
    };

    trace.iter().filter(|entry| !entry["action"].is_null()).map(step).collect()
}

pub(crate) fn choices(steps: &[Step]) -> Vec<&Value> {
    steps.iter().flat_map(|step| step.events.as_array().into_iter().flatten()).filter(|event| event["event"] == "choice").collect()
}

fn php_values(mut item: Value) -> Value {
    let each = |list: &mut Value| list.as_array_mut().into_iter().flatten().for_each(|value| *value = plain(value));
    for (name, field) in item.as_object_mut().into_iter().flatten() {
        match name.as_str() {
            "result" | "value" => *field = plain(field),
            "args" => each(field),
            "message" => field.as_object_mut().into_iter().flatten().for_each(|(_, list)| each(list)),
            _ => {}
        }
    }

    item
}

pub(crate) fn located(mut command: Value, positions: &Positions) -> Value {
    if let Some(sent) = senders(&command, positions) {
        command["at"] = json!(sent);
    }

    command
}

pub(crate) fn senders<'a>(command: &Value, positions: &'a Positions) -> Option<&'a Vec<String>> {
    let kind = command["command"].as_str().unwrap_or_default();
    let name = match kind {
        "CompleteWorkflow" => command["failure"]["class"].as_str(),
        _ => command["name"].as_str(),
    };

    positions.get(&position_key(kind, name.unwrap_or_default()))
}

fn unwrapped(reply: Value) -> Value {
    match reply {
        Value::Array(mut items) if items.len() == 1 => items.remove(0),
        Value::Object(fields) if fields.len() == 1 => fields.into_values().next().unwrap_or_default(),
        other => other,
    }
}
