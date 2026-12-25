pub mod everystate;
pub mod server;
pub mod trace;

use everystate::{Specification, State};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use twa::oracle::Host;
use twa::{Arguments, LibraryCall, Model, ModelOptions, Project};

const WORKERS: usize = 8;
const BACKSTOP: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_millis(20);
pub const OUT_OF_MEMORY: &str = "echo '{\"status\":\"error\",\"message\":\"java.lang.OutOfMemoryError\"}'; exit 255";

pub fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")
}

pub fn wait_until<T>(mut condition: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + BACKSTOP;
    loop {
        if let Some(value) = condition() {
            return value;
        }
        assert!(Instant::now() < deadline, "The condition did not come in {BACKSTOP:?}");
        std::thread::sleep(POLL);
    }
}

pub fn specification(class: &str, options: &ModelOptions) -> Specification {
    let project = Project::open(&project()).unwrap();

    Specification::new(&Model::convert(&project, class, options).unwrap())
}

pub fn assumed(assumptions: &[String], calls: &[LibraryCall]) -> Vec<String> {
    let calls = calls.iter().map(|LibraryCall { call, file, line }| not_run(call, &format!("{}:{line}", file.rsplit('/').next().unwrap())));

    assumptions.iter().cloned().chain(calls).collect()
}

pub fn not_run(call: &str, place: &str) -> String {
    format!("The model did not run {call} in {place}.")
}

pub fn options(value: Value) -> ModelOptions {
    serde_json::from_value(value).unwrap()
}

pub fn replay(paths: &[Vec<&State>], class: &str, arguments: &Arguments) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                let mut host = Host::start(&project(), class, arguments.clone()).unwrap();
                while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                    replay_path(path, &mut host);
                    host.restart().unwrap();
                }
            });
        }
    });
}

fn replay_path(path: &[&State], host: &mut Host) {
    let mut history = vec![];
    for state in path {
        history.push(&state.batch);
        if let Some(lost) = state.batch.iter().find(|event| event["event"] == "lost") {
            host.lose(lost["id"].as_u64().unwrap());
            continue;
        }
        let expected: Value = state.commands.iter().map(|frame| frame.as_array().unwrap().iter().map(command).collect::<Value>()).collect();
        let actual = mask(json!(host.deliver(&plain_events(&state.batch)).unwrap()), &expected);
        assert_eq!(actual, expected, "The SDK sent other commands after {}", json!(history));
    }
}

pub fn command(command: &Value) -> Value {
    let mut result = command.clone();
    let fields = result.as_object_mut().unwrap();
    for name in ["result", "value"] {
        if let Some(value) = fields.get_mut(name) {
            *value = plain(value);
        }
    }
    if let Some(args) = fields.get_mut("args") {
        *args = args.as_array().unwrap().iter().map(plain).collect();
    }
    if fields["command"] == json!("SignalExternalWorkflow")
        && let Some(child) = fields.remove("child")
    {
        fields.insert("workflow".into(), json!(format!("child-{child}")));
    }

    result
}

pub fn mask(actual: Value, expected: &Value) -> Value {
    if *expected == json!({ "constant": "Opaque" }) {
        return expected.clone();
    }
    match (actual, expected) {
        (Value::Array(items), Value::Array(others)) => {
            items.into_iter().enumerate().map(|(index, item)| mask(item, others.get(index).unwrap_or(&Value::Null))).collect()
        }
        (Value::Object(mut fields), Value::Object(others)) => {
            fields.retain(|name, _| others.contains_key(name) || !["searchAttributes", "memo"].contains(&name.as_str()));
            Value::Object(fields.into_iter().map(|(name, item)| (name.clone(), mask(item, others.get(&name).unwrap_or(&Value::Null)))).collect())
        }
        (other, _) => other,
    }
}

pub fn plain_events(events: &[Value]) -> Vec<Value> {
    let event = |event: &Value| {
        let mut result = event.clone();
        if let Some(value) = result.get_mut("value") {
            *value = plain(only(value));
        }
        if let Some(error) = result.get_mut("error") {
            *error = only(error).clone();
        }
        if let Some(message) = result.get_mut("message").and_then(Value::as_object_mut) {
            for args in message.values_mut() {
                *args = args.as_array().unwrap().iter().map(plain).collect();
            }
        }
        result
    };

    events.iter().filter(|event| event["event"] != "choice").map(event).collect()
}

pub fn only(value: &Value) -> &Value {
    match value {
        Value::Array(items) => &items[0],
        Value::Object(fields) => fields.values().next().unwrap(),
        other => other,
    }
}

pub fn plain(value: &Value) -> Value {
    let Value::Array(entries) = value else {
        return value.clone();
    };
    if entries.iter().enumerate().all(|(index, entry)| entry["key"] == json!(index)) {
        return entries.iter().map(|entry| plain(&entry["value"])).collect();
    }
    let fields: Map<_, _> =
        entries.iter().map(|entry| (entry["key"].as_str().map_or_else(|| entry["key"].to_string(), str::to_string), plain(&entry["value"]))).collect();

    Value::Object(fields)
}

pub fn bounded(command: &mut std::process::Command, limit: std::time::Duration) -> Option<std::process::Output> {
    let mut child = command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let read = |mut pipe: Box<dyn std::io::Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = vec![];
            pipe.read_to_end(&mut bytes).unwrap();
            bytes
        })
    };
    let stdout = read(Box::new(child.stdout.take().unwrap()));
    let stderr = read(Box::new(child.stderr.take().unwrap()));
    let deadline = std::time::Instant::now() + limit;
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Some(std::process::Output { status: child.wait().unwrap(), stdout: stdout.join().unwrap(), stderr: stderr.join().unwrap() })
}
