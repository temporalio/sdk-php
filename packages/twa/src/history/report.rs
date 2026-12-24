use super::Reader;
use super::commands::{commands, model_state, operation_ids};
use crate::error::{Error, Result};
use crate::model::Positions;
use serde_json::{Value, json};

impl Reader {
    pub(super) fn finish(&self, report: &Value, count: usize, tasks: usize, positions: &Positions) -> Result<Value> {
        let behavior = report["behavior"]
            .as_array()
            .filter(|steps| steps.len() >= count)
            .ok_or_else(|| Error::Project("The model checker did not return all workflow tasks.".into()))?;
        let steps = &behavior[behavior.len() - count..];
        let mut lines = self.lines.iter().zip(steps).filter(|(line, _)| !line.lost).peekable();
        for (index, recorded) in self.commands.iter().take(tasks).enumerate() {
            let task = index + 1;
            let mut targets = vec![];
            let mut command_ids = vec![];
            let updates = self.protocol_from.filter(|from| task >= *from).map(|_| &self.updates);
            let mut sent = vec![];
            let mut code = if let Some((line, step)) = lines.next_if(|(line, _)| line.task == task) {
                let state = model_state(step);
                let unsupported = &state["unsupportedVersion"];
                if let Some(change) = unsupported[0].as_str() {
                    let version = &unsupported[1];
                    let minimum = &unsupported[2];
                    let maximum = &unsupported[3];
                    let message = if version.as_i64() < minimum.as_i64() {
                        format!(
                            "[TMPRL1100] Workflow code removed support of version {version}. for \"{change}\" changeID. The oldest supported version is {minimum}"
                        )
                    } else {
                        format!(
                            "[TMPRL1100] Workflow code is too old to support version {version} for \"{change}\" changeID. The maximum supported version is {maximum}"
                        )
                    };
                    return Ok(json!({"conforms": false, "task": task, "events": line.events, "message": message}));
                }
                let code = commands(&state, &self.run_id, &mut command_ids, &mut targets, updates, positions, &mut sent);
                if !targets.is_empty() {
                    let ids = operation_ids(&state);
                    for (_, id) in &mut targets {
                        *id = ids.binary_search(id).map_or(0, |index| index as u64 + 1);
                    }
                }
                code
            } else {
                vec![]
            };
            if self.free_end == Some(task)
                && matches!(code.last().map(String::as_str), Some("CompleteWorkflow" | "FailWorkflow" | "CancelWorkflow" | "ContinueAsNew"))
            {
                code.pop();
            }
            let (events, mut history): (Vec<_>, Vec<_>) = recorded.iter().cloned().unzip();
            if history == code {
                for (index, id) in command_ids {
                    let event = events[index];
                    let actual = &self.command_ids[&event];
                    let expected = if id.is_empty() { event.to_string() } else { id };
                    if actual != &expected {
                        history[index].push_str(&format!(" id {actual}"));
                        code[index].push_str(&format!(" id {expected}"));
                    }
                }
                for (index, operation) in targets {
                    let target = &self.targets[&events[index]];
                    let start = self.starts.get(&operation).map_or("unknown", String::as_str);
                    if let Some(actual) = self.signal_namespaces.get(&events[index])
                        && let Some(expected) = self.names.get(&operation).and_then(|name| self.child_namespaces.get(name))
                        && !matches!(expected.as_str(), "" | "ReplayNamespace")
                        && actual != expected
                    {
                        history[index].push_str(&format!(" namespace {actual}"));
                        code[index].push_str(&format!(" namespace {expected}"));
                    }
                    if target != start {
                        history[index].push_str(&format!(" {target}"));
                        code[index].push_str(&format!(" {start}"));
                    }
                }
            }
            if history != code {
                return Ok(json!({
                    "conforms": false, "task": task, "events": events, "history": history,
                    "code": code.iter().zip(&sent).map(|(code, sent)| match sent {
                        Some(sent) => json!({"command": code, "at": sent}),
                        None => json!({"command": code}),
                    }).collect::<Vec<_>>(),
                    "message": format!("The workflow task {task} of the history sends other commands than the code.")
                }));
            }
        }
        Ok(json!({ "conforms": true, "tasks": self.tasks }))
    }
}
