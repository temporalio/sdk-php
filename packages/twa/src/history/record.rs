use super::failures::wrapped;
use super::payloads::php;
use super::{Line, Reader};
use crate::api::observed::Observed;
use serde_json::{Value, json};

impl Reader {
    pub(super) fn command(&mut self, id: u64, command: impl Into<String>) {
        if let Some(task) = self.commands.last_mut() {
            task.push((id, command.into()));
        }
    }

    pub(super) fn schedule(&mut self, event: u64, kind: String, ids: u64, name: Option<&str>) {
        self.operations.insert(event, (self.next + 1, kind));
        if let Some(name) = name {
            self.names.insert(self.next + 1, name.into());
        }
        self.next += ids;
    }

    pub(super) fn push(&mut self, id: u64, event: Value, input: Value) {
        self.pending.events.push(id);
        self.pending.batch.push(event);
        self.pending.inputs.push(input);
    }

    pub(super) fn reply(&mut self, event: u64, operation: u64, result: std::result::Result<Value, Value>) {
        let key = operation.to_string();
        let (reply, input) = match result {
            Ok(value) => (json!({ "event": "reply", "id": operation, "ok": true, "value": { &key: php(&value) } }), value),
            Err(error) => (json!({ "event": "reply", "id": operation, "ok": false, "error": { &key: error } }), Value::Null),
        };
        self.push(event, reply, input);
    }

    pub(super) fn fail(&mut self, event: u64, operation: u64, wrapper: Option<&str>, failure: Observed) {
        let error = json!({ "class": failure.class, "message": failure.message, "previous": null });
        self.reply(event, operation, Err(wrapper.map_or(error.clone(), |class| wrapped(class, error))));
        self.failures.insert(operation, failure);
    }
}

pub(super) fn started(id: u64, arguments: &[Value]) -> Value {
    json!({ "conforms": false, "task": 1, "events": [id], "message": format!("The run starts with the arguments {}, and the world does not list them.", json!(arguments)) })
}

pub(super) fn number(value: &Value) -> u64 {
    value.as_str().and_then(|text| text.parse().ok()).unwrap_or_default()
}

pub(super) fn event_type(name: &str) -> String {
    let capitalized = |word: &str| {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_string() + &letters.as_str().to_lowercase()).unwrap_or_default()
    };
    name.strip_prefix("EVENT_TYPE_").unwrap_or(name).split('_').map(capitalized).collect()
}

pub(super) fn lost(event: u64, operation: u64, task: usize) -> Line {
    Line { lost: true, task, events: vec![event], batch: vec![json!({ "event": "lost", "id": operation })], inputs: vec![Value::Null] }
}
