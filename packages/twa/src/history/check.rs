use super::commands::{model_state, operation, operation_ids};
use super::{CONFIG, Line, Reader};
use crate::compatible::undetermined;
use crate::error::{Error, Result};
use crate::model::{Model, cut_of, model_message, read_json};
use crate::options::ModelOptions;
use serde_json::{Value, json};
use std::path::Path;

const TRACE: &str = "trace.jsonl";

pub(super) enum Compared {
    Cut(Vec<String>),
    NeedsAnswer,
    Verdict(Value),
}

pub(super) fn compared(
    model: &Model,
    output: &Path,
    name: &str,
    mut reader: Reader,
    replay: &dyn Fn(&Reader) -> String,
    options: &ModelOptions,
) -> Result<Compared> {
    let path = output.join(format!("{name}.tla"));
    if model.chooses {
        std::fs::write(&path, replay(&reader))?;
    }
    for cancel in std::mem::take(&mut reader.cancels) {
        let Some(task) = reader.lines.iter().position(|line| !line.lost && line.task == cancel.task).filter(|_| !cancel.replies.is_empty()) else {
            continue;
        };
        let report = match run(model, output, name, &reader.lines[..=task])? {
            Ok(report) => report,
            Err(verdict) => return Ok(Compared::Verdict(verdict)),
        };
        let state = report["behavior"].as_array().and_then(|states| states.last()).map_or(Value::Null, model_state);
        let ids = operation_ids(&state);
        let activity = operation(&state, ids.get(cancel.operation.wrapping_sub(1) as usize).copied().unwrap_or_default());
        if activity["wait"] == false && activity["cancelled"] == true {
            reader.remove(&cancel.replies);
            if !reader.versions.is_empty() {
                std::fs::write(&path, replay(&reader))?;
            }
        }
    }
    let mut report = match run(model, output, name, &reader.lines)? {
        Ok(report) => report,
        Err(verdict) => return Ok(Compared::Verdict(verdict)),
    };

    let last = report["behavior"].as_array().and_then(|states| states.last()).map_or(Value::Null, model_state);
    let loops = cut_of(&last);
    if last["asked"] == true || !loops.is_empty() {
        let matched = if report["status"] == "conforms" { reader.lines.len() } else { report["line"].as_u64().map_or(0, |line| line as usize - 1) };
        report["behavior"].as_array_mut().map(Vec::pop);
        let prefix = reader.finish(&report, matched - 1, reader.lines[matched - 1].task.saturating_sub(1), &model.positions)?;

        return Ok(match prefix["conforms"] == false {
            true => Compared::Verdict(prefix),
            false if loops.is_empty() => Compared::NeedsAnswer,
            false => Compared::Cut(loops),
        });
    }

    match report["status"].as_str() {
        Some("conforms") => reader.finish(&report, reader.lines.len(), reader.tasks, &model.positions).map(Compared::Verdict),
        Some("mismatch") => {
            let index = report["line"].as_u64().map_or(0, |line| line as usize - 1);
            let line = &reader.lines[index];
            let task = line.task.min(reader.tasks);
            if index > 0 {
                let prefix = reader.finish(&report, index, line.task.saturating_sub(1), &model.positions)?;
                if prefix["conforms"] == false {
                    return Ok(Compared::Verdict(prefix));
                }
            }
            let message = reader.explain(index, task, options);
            Ok(Compared::Verdict(json!({ "conforms": false, "task": task, "events": line.events, "message": message })))
        }
        _ => Err(Error::Project(format!("The model checker stops with an error: {}", model_message(report["message"].as_str().unwrap_or_default())))),
    }
}

pub(super) fn run(model: &Model, output: &Path, name: &str, lines: &[Line]) -> Result<std::result::Result<Value, Value>> {
    let trace: Vec<_> = lines
        .iter()
        .map(|line| json!({ "action": "ReplayNext", "state": { "batch": line.batch.iter().map(with_world).collect::<Vec<_>>() } }).to_string())
        .collect();
    std::fs::write(output.join(TRACE), trace.join("\n") + "\n")?;
    let arguments = ["conform", "-json", "-behavior", "-trace", TRACE, "-config", CONFIG, &format!("{name}.tla")].map(String::from);
    let result = match model.start_checker(output, &arguments)? {
        Ok(result) => result,
        Err(status) => return Ok(Err(undetermined(model.limit_message(&json!({ "status": status }), None)))),
    };

    read_json(&result.stdout).map(Ok).map_err(|_| Error::Project(format!("The model checker stops with an error: {}", result.text())))
}

fn with_world(event: &Value) -> Value {
    let mut event = event.clone();
    for error in
        event.get_mut("error").and_then(Value::as_object_mut).into_iter().flat_map(|errors| errors.values_mut()).filter(|error| error["world"].is_u64())
    {
        *error = json!({ "class": error["class"], "world": error["world"] });
    }

    event
}
