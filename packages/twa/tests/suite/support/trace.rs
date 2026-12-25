use super::{only, plain_events, project};
use serde_json::{Value, json};
use twa::Arguments;
use twa::oracle::Host;

pub fn record(class: &str, arguments: &Arguments, batches: &[Value]) -> Vec<Value> {
    let mut host = Host::start(&project(), class, arguments.clone()).unwrap();
    let mut trace = vec![json!({ "state": { "batch": [] } })];
    for batch in batches {
        let frames = host.deliver(&plain_events(batch.as_array().unwrap())).unwrap();
        trace.push(observation(batch, &frames));
    }

    trace
}

pub fn observation(batch: &Value, frames: &[Value]) -> Value {
    let frames: Value = frames.iter().map(|frame| frame.as_array().unwrap().iter().map(command).collect::<Value>()).collect();

    json!({ "state": { "batch": batch.as_array().unwrap().iter().map(event).collect::<Value>(), "state": { "commands": frames, "...": 0 } } })
}

fn event(event: &Value) -> Value {
    let mut result = names(event);
    if let Some(value) = result.get_mut("value") {
        let id = event["id"].to_string();
        *value = json!({ &id: encode(only(&event["value"])) });
    }

    result
}

fn command(command: &Value) -> Value {
    let mut result = command.clone();
    result.as_object_mut().unwrap().shift_remove("attempts");
    for (name, value) in result.as_object_mut().unwrap() {
        *value = match name.as_str() {
            "result" | "value" => encode(value),
            "args" => value.as_array().unwrap().iter().map(encode).collect(),
            _ => names(value),
        };
    }

    result
}

fn encode(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().enumerate().map(|(index, item)| json!({ "key": index, "value": encode(item) })).collect(),
        Value::Object(fields) => fields.iter().map(|(name, item)| json!({ "key": name, "value": encode(item) })).collect(),
        other => names(other),
    }
}

fn names(value: &Value) -> Value {
    match value {
        Value::Null => json!("PhpNull"),
        Value::Array(items) => items.iter().map(names).collect(),
        Value::Object(fields) => Value::Object(fields.iter().map(|(name, item)| (name.clone(), names(item))).collect()),
        other => other.clone(),
    }
}
