use super::trace::{Step, Trace};
use super::value::at;
use crate::checks::{CLAIM, COUNT, Check, DATA, EXCEPTION, FAILURE, TEXT};
use serde_json::Value;
use std::collections::BTreeSet;

const UNNAMED: &str = "a condition that the search does not name in its limit";

pub fn is_assumed(check: &Check, trace: &Trace) -> bool {
    let guessed = trace.last("guessed").and_then(Value::as_array);

    assumed_wait(check, trace).is_some() || guessed.into_iter().flatten().filter_map(Value::as_str).any(|kind| !check.permits(kind))
}

fn assumed_wait(check: &Check, trace: &Trace) -> Option<String> {
    let wait = trace.last("assumed").filter(|_| check.needs_known_waits())?["wait"].as_str()?;

    (!wait.is_empty()).then(|| wait.into())
}

pub fn made_up(trace: &Trace) -> BTreeSet<String> {
    let named = trace.steps().iter().flat_map(|step| step.events.iter().filter_map(move |event| named(event, step)));

    named.filter(|(kind, _)| [COUNT, TEXT].contains(kind)).map(|(_, name)| name).collect()
}

pub fn named_assumptions(check: &Check, trace: Option<&Trace>) -> Vec<String> {
    let names = trace.map_or_else(Vec::new, |trace| assumptions(check, trace));

    if names.is_empty() { vec![UNNAMED.into()] } else { names }
}

fn assumptions(check: &Check, trace: &Trace) -> Vec<String> {
    let mut names = vec![];
    for step in trace.steps() {
        for (kind, name) in step.events.iter().filter_map(|event| named(event, step)) {
            if kind == EXCEPTION {
                names.pop();
            }
            if !check.permits(kind) && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names.extend(assumed_wait(check, trace));

    names
}

fn named(event: &Value, step: &Step) -> Option<(&'static str, String)> {
    let text = |field: &str| event[field].as_str().unwrap_or_default();

    match text("event") {
        "choice" => Some((DATA, format!("the unknown condition at {} is {}", text("place"), event["answer"]))),
        "supposed" => Some((if event["kind"] == TEXT { TEXT } else { COUNT }, text("name").into())),
        "claim" => Some((CLAIM, text("name").into())),
        "raise" => Some((EXCEPTION, format!("{} at {} raises {}", text("call"), text("place"), text("class")))),
        "reply" => {
            let need = event["need"].as_str()?;
            let name = at(&step.state["operations"], &event["id"])["name"].as_str().unwrap_or_default();

            Some((FAILURE, format!("{} of {name} needs {need}", cause(at(&event["error"], &event["id"])))))
        }
        _ => None,
    }
}

fn cause(error: &Value) -> &str {
    let cause = &error["previous"];

    cause["class"].as_str().or_else(|| error["class"].as_str()).unwrap_or_default()
}
