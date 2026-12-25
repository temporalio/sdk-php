use super::steps::{Step, choices};
use crate::api::failures;
use crate::api::limits::{Limits, Operation};
use crate::error::Result;
use crate::implementation;
use crate::options::ModelOptions;
use crate::project::Project;
use crate::tla;
use indexmap::IndexMap;
use serde_json::Value;

pub(super) struct AssumedFailure {
    name: String,
    limits: usize,
    need: String,
}

pub(super) struct AssumedFailures {
    pub(super) failures: Vec<AssumedFailure>,
    pub(super) errors: String,
    pub(super) certain_errors: String,
}

pub(super) fn read_implementations(project: &Project, limits: &mut IndexMap<String, Vec<Limits>>) -> Result<()> {
    for (name, calls) in limits {
        let mut calls = calls.iter_mut().filter(|limits| matches!(limits.operation, Operation::Activity | Operation::Local)).peekable();
        if calls.peek().is_none() {
            continue;
        }
        let thrown = implementation::thrown(project, name)?;
        calls.for_each(|limits| limits.thrown = thrown.clone());
    }

    Ok(())
}

pub(super) fn assumed_failures(options: &ModelOptions, limits: &IndexMap<String, Vec<Limits>>) -> Vec<AssumedFailure> {
    let is_open = |name: &str| options.operation(&options.failures, name).is_some_and(|failures| failures.iter().any(|given| given.is_open()));
    let of = |(name, calls): (&String, &Vec<Limits>)| {
        let needs = calls.iter().enumerate().filter_map(|(index, limits)| Some((index, failures::assumption(limits)?)));

        needs.map(|(limits, need)| AssumedFailure { name: name.clone(), limits, need }).collect::<Vec<_>>()
    };

    limits.iter().filter(|(name, _)| is_open(name)).flat_map(of).collect()
}

impl AssumedFailure {
    pub(super) fn is_of(&self, name: &str, limits: usize) -> bool {
        self.name == name && self.limits == limits
    }
}

impl AssumedFailures {
    pub(super) fn certain(&self, module: &str) -> String {
        module.replacen(&self.errors, &self.certain_errors, 1)
    }

    pub(super) fn needs(&self, steps: &[Step], last: &Value) -> Option<String> {
        let events = steps.iter().flat_map(|step| step.events.as_array().into_iter().flatten());
        let failed = events.filter(|event| event["event"] == "reply" && event["ok"] == false && event["error"]["previous"]["class"] != "CanceledFailure");
        let is_named =
            |event: &&Value| choices(steps).iter().any(|choice| !choice["reason"].is_null() && choice["reason"] == event["error"]["previous"]["unknownKind"]);
        let mut needs = IndexMap::new();
        for id in failed.filter(|event| !is_named(event)).filter_map(|event| event["id"].as_u64()) {
            let operation = operation(&last["operations"], id);
            let limits = operation["limits"].as_u64().unwrap_or_default();
            let found = self.failures.iter().find(|failure| failure.is_of(operation["name"].as_str().unwrap_or_default(), limits as usize));
            needs.extend(found.map(|failure| (tla::string(&failure.name), format!("The run needs a failure of {}. {}", failure.name, failure.need))));
        }
        let never = needs.keys().map(|name| format!("{name}: []")).collect::<Vec<_>>().join(", ");
        let needs = needs.into_values().collect::<Vec<_>>().join(" ");

        (!needs.is_empty()).then(|| {
            format!("{needs} Give the option \"failures\": {{{never}}} for no failure, or [\"<message>\"] in the place of [] for a failure that occurs.")
        })
    }
}

fn operation(operations: &Value, id: u64) -> &Value {
    match operations {
        Value::Array(items) => id.checked_sub(1).and_then(|index| items.get(index as usize)).unwrap_or(&Value::Null),
        fields => &fields[id.to_string()],
    }
}
