use super::{Line, Reader};
use crate::compiler::OPAQUE;
use crate::error::Result;
use serde_json::{Value, json};
use std::collections::HashMap;

impl Reader {
    pub(super) fn start_task(&mut self) {
        let mut task = std::mem::take(&mut self.current);
        let mut order: Vec<usize> = (0..task.batch.len()).collect();
        order.sort_by_key(|&index| rank(&task.batch[index]));
        for &index in &order {
            if task.batch[index]["event"] == "update" {
                let key = format!("update-{}", self.messages + 1);
                self.updates.insert(key.clone(), task.batch[index]["update"].as_str().unwrap_or_default().into());
                task.batch[index]["update"] = Value::String(key);
            }
            if matches!(task.batch[index]["event"].as_str(), Some("signal" | "update")) {
                self.messages += 1;
            }
        }
        let pick = |items: &mut Vec<Value>| order.iter().map(|&index| items[index].take()).collect();
        let sorted = Line {
            lost: false,
            task: task.task,
            events: order.iter().map(|&index| task.events[index]).collect(),
            batch: pick(&mut task.batch),
            inputs: pick(&mut task.inputs),
        };
        if !sorted.batch.is_empty() {
            self.lines.push(sorted);
        }
        self.lines.append(&mut self.lost);
        self.current = Line { task: self.tasks, ..std::mem::take(&mut self.pending) };
    }

    pub(super) fn remove(&mut self, events: &[u64]) {
        for line in &mut self.lines {
            let kept: Vec<_> = (0..line.events.len()).filter(|&index| !events.contains(&line.events[index])).collect();
            line.batch = kept.iter().map(|&index| line.batch[index].take()).collect();
            line.inputs = kept.iter().map(|&index| line.inputs[index].take()).collect();
            line.events = kept.iter().map(|&index| line.events[index]).collect();
        }
        self.lines.retain(|line| !line.batch.is_empty());
    }

    pub(super) fn forget_unknown_results(&mut self, unknown: &[String]) -> Result<()> {
        let is_unknown = |names: &HashMap<u64, String>, operation: u64| names.get(&operation).is_some_and(|name| unknown.contains(name));
        if let Some(index) = self.outside_the_model.iter().position(|(operation, _)| !is_unknown(&self.names, *operation)) {
            return Err(self.outside_the_model.swap_remove(index).1);
        }
        for event in self.lines.iter_mut().flat_map(|line| &mut line.batch).filter(|event| event["event"] == "reply" && event["ok"] == true) {
            let operation = event["id"].as_u64().unwrap_or_default();
            if is_unknown(&self.names, operation) {
                event["value"] = json!({ operation.to_string(): OPAQUE });
            }
        }

        Ok(())
    }
}

fn rank(event: &Value) -> u8 {
    match event["event"].as_str() {
        Some("start") => 0,
        Some("signal" | "cancel") => 1,
        Some("reply") => 2,
        _ => 3,
    }
}
