mod arguments;
mod case;
mod form;
mod parse;

use crate::api::failures::Questions;
use crate::api::given::Given;
use crate::breadth::Breadth;
use crate::rules::Rule;
use form::{allows, invalid};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

pub use arguments::Arguments;
pub use case::Case;
pub use form::command_line_integer;
pub(crate) use form::distance;

const OBJECT: &str = r#"The options file must contain one JSON object. Example: {"cancellable": true}."#;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(remote = "Self", default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ModelOptions {
    pub arguments: Arguments,
    #[serde(skip)]
    pub(crate) arguments_omitted: bool,
    pub results: IndexMap<String, Vec<Value>>,
    pub failures: IndexMap<String, Vec<Given>>,
    pub signals: IndexMap<String, Vec<Vec<Value>>>,
    pub updates: IndexMap<String, Vec<Vec<Value>>>,
    pub max_messages: usize,
    #[serde(skip)]
    pub(crate) max_messages_omitted: bool,
    pub cancellable: bool,
    pub flags: Flags,
    pub batch_size: usize,
    pub lost_attempts: usize,
    pub max_operations: Option<usize>,
    pub invariants: IndexMap<String, String>,
    pub properties: IndexMap<String, String>,
    pub rules: IndexMap<String, Rule>,
    pub standard: Standard,
    #[serde(skip)]
    pub(crate) standard_omitted: bool,
    #[serde(skip)]
    pub(crate) failures_omitted: bool,
    pub seconds: Option<u64>,
    pub memory: Option<u32>,
    pub alternatives: Option<Alternatives>,
    #[serde(skip)]
    pub(crate) without_sampling: bool,
    #[serde(skip)]
    pub(crate) parallel_checks: u32,
    #[serde(skip)]
    pub(crate) cache: Option<PathBuf>,
    #[serde(skip)]
    pub(crate) breadth: Breadth,
    #[serde(skip)]
    pub(crate) known_messages: bool,
    #[serde(skip)]
    pub(crate) questions: Questions,
    #[serde(skip)]
    pub(crate) minimum_versions: Option<String>,
    #[serde(skip)]
    pub merged: Option<Vec<String>>,
    #[serde(skip)]
    pub(crate) only_checks: Option<Vec<String>>,
    pub matcher_keys: bool,
}

impl<'de> Deserialize<'de> for ModelOptions {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let fields = value.as_object().ok_or_else(|| serde::de::Error::custom(OBJECT))?;
        let mut key = "";
        let entries = fields.iter().map(|(name, item)| {
            key = name.as_str();
            (key, item)
        });
        let options = serde::de::value::MapDeserializer::<_, serde_json::Error>::new(entries);
        let mut options = Self::deserialize(options).map_err(|_| serde::de::Error::custom(invalid(key)))?;
        let integers = [
            ("maxMessages", Some(options.max_messages as u64)),
            ("batchSize", Some(options.batch_size as u64)),
            ("lostAttempts", Some(options.lost_attempts as u64)),
            ("maxOperations", options.max_operations.map(|bound| bound as u64)),
            ("seconds", options.seconds),
            ("memory", options.memory.map(u64::from)),
        ];
        if let Some((key, _)) = integers.iter().find(|(key, value)| value.is_some_and(|value| !allows(key, value))) {
            return Err(serde::de::Error::custom(invalid(key)));
        }
        options.arguments_omitted = !fields.contains_key("arguments");
        options.max_messages_omitted = !fields.contains_key("maxMessages");
        options.standard_omitted = !fields.contains_key("standard");
        options.failures_omitted = !fields.contains_key("failures");
        Ok(options)
    }
}

impl Default for ModelOptions {
    fn default() -> Self {
        Self {
            arguments: Arguments::List(vec![]),
            arguments_omitted: true,
            results: IndexMap::new(),
            failures: IndexMap::new(),
            signals: IndexMap::new(),
            updates: IndexMap::new(),
            max_messages: 1,
            max_messages_omitted: true,
            cancellable: false,
            flags: Flags::default(),
            batch_size: 1,
            lost_attempts: 0,
            max_operations: None,
            invariants: IndexMap::new(),
            properties: IndexMap::new(),
            rules: IndexMap::new(),
            standard: Standard::Switch(false),
            standard_omitted: true,
            failures_omitted: true,
            seconds: None,
            memory: None,
            alternatives: None,
            without_sampling: false,
            parallel_checks: 0,
            cache: None,
            known_messages: false,
            breadth: Breadth::Wide,
            questions: Questions::default(),
            minimum_versions: None,
            merged: None,
            only_checks: None,
            matcher_keys: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Alternatives {
    Types,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Standard {
    Switch(bool),
    Case { given: Box<Case> },
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(try_from = "IndexMap<String, bool>", rename_all = "camelCase")]
pub struct Flags {
    pub workflow_deferred_handler_start: bool,
    pub propagate_cancellation_to_new_scopes: bool,
}

impl TryFrom<IndexMap<String, bool>> for Flags {
    type Error = String;

    fn try_from(values: IndexMap<String, bool>) -> std::result::Result<Self, String> {
        let mut flags = Self::default();
        for (name, enabled) in values {
            match name.as_str() {
                "workflowDeferredHandlerStart" => flags.workflow_deferred_handler_start = enabled,
                "propagateCancellationToNewScopes" => flags.propagate_cancellation_to_new_scopes = enabled,
                _ => return Err(format!("The flag {name} is not known.")),
            }
        }
        Ok(flags)
    }
}

impl ModelOptions {
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        let arguments = self.arguments.tuples().into_iter().flat_map(|(_, arguments)| arguments);
        let messages = self.signals.values().chain(self.updates.values()).flatten().flatten();

        arguments.chain(self.results.values().flatten()).chain(messages)
    }

    pub(crate) fn is_without_failures(&self) -> bool {
        self.failures_omitted && self.failures.is_empty()
    }

    pub fn operation<'a, T>(&self, map: &'a IndexMap<String, T>, name: &str) -> Option<&'a T> {
        let matcher = |name: &str| name.rsplit('.').next().unwrap_or(name).to_string();
        map.get(name).or_else(|| self.matcher_keys.then(|| map.iter().find(|(key, _)| matcher(key) == matcher(name)).map(|(_, value)| value)).flatten())
    }
}
