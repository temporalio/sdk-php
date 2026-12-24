use super::check::Check;
use super::limits::is_limit;
use super::outcome::{holds, stopped};
use super::trace::read_json;
use super::{Model, SAMPLED_REPORT};
use crate::error::Result;
use crate::value::parse_value;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

const CONFORM_VIOLATES_AN_INVARIANT: i32 = 12;
const SAMPLE_DEPTHS: [usize; 5] = [128, 256, 512, 1024, 2048];
const SAMPLED_RUNS: u64 = 10;
const SEED: &str = "1";
const SAMPLED_TRACE: &str = "sampled.jsonl";
const NULL: &str = "PhpNull";

#[derive(Deserialize)]
pub(super) struct Sampled {
    pub(super) trace: Vec<SampledStep>,
}

#[derive(Deserialize)]
pub(super) struct SampledStep {
    action: Option<String>,
    pub(super) state: SampledState,
}

#[derive(Deserialize)]
pub(super) struct SampledState {
    batch: String,
}

impl Model {
    pub(super) fn sample(&self, directory: &Path, check: &Check) -> Result<std::result::Result<Value, Option<(u64, usize)>>> {
        let mut sampled = None;
        let mut runs = 0;
        for depth in SAMPLE_DEPTHS {
            let arguments = ["-simulate".into(), format!("num={SAMPLED_RUNS}"), "-depth".into(), depth.to_string(), "-seed".into(), SEED.into()];
            let report = self.run(directory, check, &arguments, false)?;
            if is_limit(&report) {
                break;
            }
            if !holds(&report, check)? {
                match self.confirmed(directory, check)? {
                    Some(true) => return Ok(Ok(read_json(&directory.join(SAMPLED_REPORT)).map_err(|error| stopped(check, error))?)),
                    Some(false) => {}
                    None => break,
                }
            }
            runs += report["traces"].as_u64().unwrap_or_default();
            sampled = Some((runs, depth));
        }

        Ok(Err(sampled))
    }

    fn confirmed(&self, directory: &Path, check: &Check) -> Result<Option<bool>> {
        let sampled: Sampled = read_json(&directory.join(SAMPLED_REPORT)).map_err(|error| stopped(check, error))?;
        let observations: Vec<_> = sampled
            .trace
            .into_iter()
            .map(|step| {
                let batch = observed(parse_value(&step.state.batch));
                match step.action {
                    Some(action) => json!({"action": action, "state": {"batch": batch}}),
                    None => json!({"state": {"batch": batch}}),
                }
                .to_string()
            })
            .collect();
        std::fs::write(directory.join(SAMPLED_TRACE), observations.join("\n") + "\n")?;
        let arguments = ["conform", "-json", "-trace", SAMPLED_TRACE, "-config", &format!("{}.cfg", check.definition), &format!("{}.tla", self.name)];
        let output = self.start_checker(directory, &arguments.map(String::from))?;

        Ok(output.ok().map(|output| output.status.code() == Some(CONFORM_VIOLATES_AN_INVARIANT)))
    }
}

pub(super) fn observed(value: Value) -> Value {
    match value {
        Value::Null => NULL.into(),
        Value::Array(items) => items.into_iter().map(observed).collect(),
        Value::Object(mut fields) if fields.len() == 1 && fields.contains_key("constant") => fields.remove("constant").unwrap_or_default(),
        Value::Object(fields) => Value::Object(fields.into_iter().map(|(name, field)| (name, observed(field))).collect()),
        other => other,
    }
}
