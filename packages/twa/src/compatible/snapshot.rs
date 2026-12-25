use super::compare::compare;
use super::{Earlier, earlier_model, later_model, remove_checks};
use crate::api::failures::Questions;
use crate::error::{Error, Result, read_file};
use crate::runtime;
use crate::{Arguments, ModelOptions, Project};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const FORMAT: u64 = 1;

impl Project {
    pub fn snapshot(&self, class: &str, file: &Path, options: Option<&Path>) -> Result<usize> {
        let options: Value = match options {
            Some(path) => serde_json::from_slice(&read_file(path)?).map_err(|error| Error::Project(error.to_string()))?,
            None => json!({}),
        };
        let mut world: ModelOptions = serde_json::from_value(options.clone()).map_err(|error| Error::Project(error.to_string()))?;
        world.seconds = None;
        world.questions = Questions::each();
        let earlier = earlier_model(self, class, world)?;
        let arguments = match earlier.arguments {
            Arguments::List(values) => Value::Array(values),
            Arguments::Named(values) => json!(values),
        };
        let snapshot = json!({
            "format": FORMAT, "runtime": runtime_hash(), "class": class, "options": options,
            "arguments": arguments, "results": earlier.results, "unknown": earlier.unknown, "positions": earlier.positions, "definitions": earlier.definitions, "module": earlier.module, "config": earlier.config, "chooses": earlier.chooses
        });
        fs::write(file, snapshot.to_string())?;
        Ok(earlier.positions.len())
    }

    pub fn compatible_snapshot(file: &Path, project: &Path, class: &str, directory: &Path, default_seconds: u64) -> Result<Value> {
        let path = file.display();
        let invalid = || Error::Project(format!("The file {path} is not a snapshot of twa."));
        let snapshot: Value = serde_json::from_slice(&read_file(file)?).map_err(|_| invalid())?;
        let format = snapshot["format"].as_u64().ok_or_else(invalid)?;
        if format != FORMAT {
            return Err(Error::Project(format!("The snapshot {path} has the format {format}, and this version reads the format {FORMAT}.")));
        }
        if !snapshot["class"].is_string() || !snapshot["runtime"].is_string() {
            return Err(invalid());
        }
        if snapshot["runtime"] != runtime_hash() {
            return Err(Error::Project(format!("The snapshot {path} comes from another version of twa. Make it again.")));
        }
        let mut earlier: Earlier = serde_json::from_value(snapshot).map_err(|_| invalid())?;
        remove_checks(&mut earlier.options);
        earlier.options.seconds.get_or_insert(default_seconds);
        let later = Project::open(project)?;
        let later = later_model(&earlier, &later, &later.resolve(class)?)?;
        compare(earlier, later, directory)
    }
}

fn runtime_hash() -> String {
    let hash = runtime::FILES
        .iter()
        .flat_map(|(_, text)| text.bytes().chain([0]))
        .fold(0xcbf29ce484222325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3));
    format!("{hash:016x}")
}
