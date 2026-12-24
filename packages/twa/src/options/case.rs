use super::arguments::Arguments;
use super::form::{allows, invalid};
use super::{ModelOptions, Standard};
use crate::api::given::Given;
use crate::error::{Error, Result};
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Case {
    pub arguments: Option<Vec<String>>,
    pub results: IndexMap<String, Vec<Value>>,
    pub failures: IndexMap<String, Vec<Given>>,
    pub signals: IndexMap<String, Vec<Vec<Value>>>,
    pub updates: IndexMap<String, Vec<Vec<Value>>>,
    pub cancellable: Option<bool>,
    pub max_messages: Option<usize>,
    pub batch_size: Option<usize>,
    pub lost_attempts: Option<usize>,
    pub max_operations: Option<usize>,
}

impl Case {
    pub fn narrow(&self, world: &ModelOptions, owner: &str) -> Result<ModelOptions> {
        let refusal = |text: String| Err(Error::Project(format!("The case of {owner} {text}.")));
        let mut case = ModelOptions {
            invariants: IndexMap::new(),
            properties: IndexMap::new(),
            rules: IndexMap::new(),
            standard: Standard::Switch(false),
            max_messages_omitted: world.max_messages_omitted && self.max_messages.is_none(),
            ..world.clone()
        };
        if let Some(names) = &self.arguments {
            let Arguments::Named(tuples) = &world.arguments else {
                return Err(Error::Project(format!("The world has no argument tuple {}.", names.first().map_or("", String::as_str))));
            };
            if names.is_empty() {
                return refusal("has no argument tuple".into());
            }
            if let Some(name) = names.iter().find(|name| !tuples.contains_key(*name)) {
                return Err(Error::Project(format!("The world has no argument tuple {name}.")));
            }
            case.arguments =
                Arguments::Named(tuples.iter().filter(|(name, _)| names.contains(name)).map(|(name, arguments)| (name.clone(), arguments.clone())).collect());
        }
        if let Some(value) = subset(&self.failures, &world.failures, &mut case.failures) {
            return refusal(format!("adds the failure {} of {}", value.1.label(), value.0));
        }
        if let Some((name, value)) = subset(&self.results, &world.results, &mut case.results) {
            return refusal(format!("adds the result {} of {name}", serde_json::to_string(value).unwrap_or_default()));
        }
        if let Some((name, _)) = self.results.iter().find(|(name, values)| values.is_empty() && case.failures.get(*name).is_none_or(Vec::is_empty)) {
            return refusal(format!("removes each result of {name}"));
        }
        if let Some((name, _)) = subset(&self.signals, &world.signals, &mut case.signals) {
            return refusal(format!("adds the signal {name}"));
        }
        if let Some((name, _)) = subset(&self.updates, &world.updates, &mut case.updates) {
            return refusal(format!("adds the update {name}"));
        }
        if let Some(cancellable) = self.cancellable {
            if cancellable && !world.cancellable {
                return refusal("adds the cancellation".into());
            }
            case.cancellable = cancellable;
        }
        for (key, value, bound) in [
            ("maxMessages", self.max_messages, &mut case.max_messages),
            ("batchSize", self.batch_size, &mut case.batch_size),
            ("lostAttempts", self.lost_attempts, &mut case.lost_attempts),
        ] {
            if let Some(value) = value {
                if value > *bound {
                    return refusal(format!("makes {key} larger"));
                }
                *bound = value;
            }
        }
        if let Some(value) = self.max_operations {
            if !allows("maxOperations", value as u64) {
                return Err(Error::Project(invalid("maxOperations")));
            }
            if world.max_operations.is_some_and(|bound| value > bound) {
                return refusal("makes maxOperations larger".into());
            }
            case.max_operations = Some(value);
        }

        Ok(case)
    }
}

fn subset<'a, T: Clone + PartialEq>(
    case: &'a IndexMap<String, Vec<T>>,
    world: &IndexMap<String, Vec<T>>,
    target: &mut IndexMap<String, Vec<T>>,
) -> Option<(&'a str, &'a T)> {
    for (name, values) in case {
        let known = world.get(name).map_or(&[][..], Vec::as_slice);
        if let Some(value) = values.iter().find(|value| !known.contains(value)) {
            return Some((name, value));
        }
        target.insert(name.clone(), known.iter().filter(|value| values.contains(value)).cloned().collect());
    }

    None
}
