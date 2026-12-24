use serde::de::{Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io;
use std::path::Path;

const PHP_VALUES: [&str; 5] = ["args", "result", "value", "message", "arguments"];

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum EventName {
    Start,
    Signal,
    Update,
    Cancel,
    Reply,
    Lost,
    Choice,
}

#[derive(Deserialize, Serialize)]
pub(crate) enum CommandName {
    ExecuteActivity,
    ExecuteLocalActivity,
    NewTimer,
    ExecuteChildWorkflow,
    SignalExternalWorkflow,
    CancelExternalWorkflow,
    GetChildWorkflowExecution,
    ExecuteNexusOperation,
    GetNexusOperationStarted,
    SideEffect,
    Cancel,
    CompleteWorkflow,
    ContinueAsNew,
    Panic,
    UndefinedResponse,
    UpdateValidated,
    UpdateCompleted,
    Ack,
    UpsertWorkflowSearchAttributes,
    UpsertWorkflowTypedSearchAttributes,
    UpsertMemo,
}

#[derive(Deserialize)]
pub(super) struct TraceEvent {
    pub(super) event: EventName,
    #[serde(flatten)]
    pub(super) fields: serde_json::Map<String, Value>,
}

#[derive(Deserialize)]
pub(super) struct TraceCommand {
    pub(super) command: CommandName,
    #[serde(flatten)]
    pub(super) fields: serde_json::Map<String, Value>,
}

pub(super) struct WithTheLastState(pub(super) serde_json::Map<String, Value>);

impl<'de> Deserialize<'de> for WithTheLastState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_map(WithTheLastState(serde_json::Map::new()))
    }
}

impl<'de> Visitor<'de> for WithTheLastState {
    type Value = Self;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a report of the model checker")
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut fields: A) -> std::result::Result<Self, A::Error> {
        while let Some(name) = fields.next_key::<String>()? {
            let value = match name.as_str() {
                "trace" => Value::Array(fields.next_value::<StartAndLastState>()?.0),
                _ => fields.next_value()?,
            };
            self.0.insert(name, value);
        }

        Ok(self)
    }
}

#[derive(Default)]
pub(super) struct StartAndLastState(pub(super) Vec<Value>);

impl<'de> Deserialize<'de> for StartAndLastState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_seq(StartAndLastState::default())
    }
}

impl<'de> Visitor<'de> for StartAndLastState {
    type Value = Self;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a trace")
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut states: A) -> std::result::Result<Self, A::Error> {
        let initial = states.next_element()?;
        while let Some(state) = states.next_element()? {
            self.0.truncate(1);
            self.0.push(state);
        }
        if self.0.is_empty() {
            self.0.extend(initial);
        }

        Ok(self)
    }
}

pub(super) fn trace_events<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Value, D::Error> {
    let events = Vec::<TraceEvent>::deserialize(deserializer)?;
    Ok(sorted(events.into_iter().map(|event| named(event.fields, "event", json!(event.event))).collect()))
}

pub(super) fn trace_commands<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Value, D::Error> {
    let commands = Vec::<TraceCommand>::deserialize(deserializer)?;
    Ok(sorted(commands.into_iter().map(|command| named(command.fields, "command", json!(command.command))).collect()))
}

pub(super) fn named(mut fields: serde_json::Map<String, Value>, key: &str, name: Value) -> Value {
    fields.insert(key.into(), name);
    Value::Object(fields)
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> std::result::Result<T, serde_json::Error> {
    let file = std::fs::File::open(path).map_err(serde_json::Error::io)?;

    serde_json::from_reader(io::BufReader::new(file))
}

pub(crate) fn sorted(value: Value) -> Value {
    match value {
        Value::Array(items) => items.into_iter().map(sorted).collect(),
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.into_iter().collect();
            fields.sort_by(|(left, _), (right, _)| left.cmp(right));
            Value::Object(
                fields.into_iter().map(|(name, item)| (name.clone(), if PHP_VALUES.contains(&name.as_str()) { item } else { sorted(item) })).collect(),
            )
        }
        other => other,
    }
}
