use super::{HEADER, Model};
use crate::model::merged;
use crate::options::{Arguments, ModelOptions};
use crate::runtime;
use crate::value::parse_value;
use serde_json::{Value, json};
use std::io;
use std::path::{Path, PathBuf};

impl Model {
    pub fn save(&self, directory: &Path) -> io::Result<PathBuf> {
        std::fs::create_dir_all(directory)?;
        runtime::save(directory)?;
        if self.merged {
            std::fs::write(directory.join("MergedRuntime.tla"), merged::RUNTIME)?;
        }
        std::fs::write(directory.join(format!("{}.cfg", self.name)), &self.config)?;
        let path = directory.join(format!("{}.tla", self.name));
        std::fs::write(&path, &self.module)?;

        Ok(path)
    }
}

pub(super) fn config(options: &ModelOptions) -> String {
    let mut lines = vec![format!("SPECIFICATION Spec\n{HEADER}")];
    lines.extend(options.invariants.keys().map(|name| format!("INVARIANT {name}\n")));
    lines.extend(options.properties.keys().map(|name| format!("PROPERTY {name}\n")));

    lines.concat()
}

pub(super) fn is_guessed(report: &Value) -> bool {
    let last = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"]["state"].as_str());

    last.is_some_and(|last| parse_value(last)["guessed"] == true)
}

pub(crate) fn has_start_values(options: &ModelOptions, arguments: &Arguments) -> bool {
    options.arguments_omitted == matches!(arguments, Arguments::Named(_))
}

pub(crate) fn write_start_values(events: &mut Value, arguments: &Arguments) {
    for event in events.as_array_mut().into_iter().flatten().filter(|event| event["event"] == "start") {
        if let Some((_, values)) = arguments.tuples().into_iter().find(|(tuple, _)| *tuple == event["arguments"].as_str()) {
            event["arguments"] = json!(values);
        }
    }
}
