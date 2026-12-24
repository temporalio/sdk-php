use crate::api::failures::Questions;
use crate::api::given::Given;
use crate::breadth::Breadth;
use crate::error::{Error, Result, nested_json};
use crate::rules::Rule;
use crate::tla;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Arguments {
    List(Vec<Value>),
    Named(IndexMap<String, Vec<Value>>),
}

impl ModelOptions {
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        let arguments = self.arguments.tuples().into_iter().flat_map(|(_, arguments)| arguments);
        let messages = self.signals.values().chain(self.updates.values()).flatten().flatten();

        arguments.chain(self.results.values().flatten()).chain(messages)
    }
}

impl Arguments {
    pub fn tuples(&self) -> Vec<(Option<&str>, &[Value])> {
        match self {
            Self::List(arguments) => vec![(None, arguments)],
            Self::Named(tuples) => tuples.iter().map(|(name, arguments)| (Some(name.as_str()), arguments.as_slice())).collect(),
        }
    }
}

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

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Standard {
    Switch(bool),
    Case { given: Box<Case> },
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    #[default]
    Model,
    Run,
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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Alternatives {
    Types,
}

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
    pub engine: Engine,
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
    pub(crate) only_checks: Option<Vec<String>>,
    pub matcher_keys: bool,
}

enum Form {
    Text(&'static str),
    Integer(u64, u64, &'static str),
}

const LARGEST_COUNT: u64 = tla::LARGEST_INTEGER as u64;
const LARGEST_SECONDS: u64 = 86400;
const LARGEST_MEMORY: u64 = 1048576;

const OPTIONS: &[(&str, Form, &str)] = &[
    ("arguments", Form::Text("be a list of arguments or an object with at least one named list"), r#"{"small": [1]}"#),
    ("results", Form::Text("map each operation name to a list of results"), r#"{"pay": [true, false]}"#),
    (
        "failures",
        Form::Text("map each operation name to a list of failures. Each failure is a message or an object with class, message, type or nonRetryable"),
        r#"{"pay": ["closed"]}"#,
    ),
    ("signals", Form::Text("map each signal name to a list of deliveries. Each delivery is a list of arguments"), r#"{"addName": [["Anna"]]}"#),
    ("updates", Form::Text("map each update name to a list of deliveries. Each delivery is a list of arguments"), r#"{"add": [[1]]}"#),
    ("maxMessages", Form::Integer(0, LARGEST_COUNT, ""), "2"),
    ("cancellable", Form::Text("be true or false"), "true"),
    ("flags", Form::Text("map workflowDeferredHandlerStart or propagateCancellationToNewScopes to true or false"), r#"{"workflowDeferredHandlerStart": true}"#),
    ("batchSize", Form::Integer(1, LARGEST_COUNT, ""), "1"),
    ("lostAttempts", Form::Integer(0, LARGEST_COUNT, ""), "1"),
    ("maxOperations", Form::Integer(0, LARGEST_COUNT, ""), "8"),
    ("invariants", Form::Text("map each name to a TLA+ formula in a string"), r#"{"Safe": "TRUE"}"#),
    ("properties", Form::Text("map each name to a temporal TLA+ formula in a string"), r#"{"Ends": "<> (Status = \"completed\")"}"#),
    ("rules", Form::Text("map each rule name to a rule with one check and an optional given case"), r#"{"Ends": {"eventually": "finished"}}"#),
    ("standard", Form::Text("be true, false or an object with a given case"), r#"{"given": {"cancellable": false}}"#),
    ("engine", Form::Text(r#"be "model" or "run""#), r#""model""#),
    ("seconds", Form::Integer(0, LARGEST_SECONDS, ""), "30"),
    ("memory", Form::Integer(2, LARGEST_MEMORY, " MB"), "1024"),
    ("alternatives", Form::Text(r#"be "types""#), r#""types""#),
    ("matcherKeys", Form::Text("be true or false"), "true"),
];

impl Form {
    fn text(&self) -> String {
        match self {
            Self::Text(text) => (*text).into(),
            Self::Integer(least, largest, unit) => format!("be an integer from {least} to {largest}{unit}"),
        }
    }
}

fn allows(key: &str, value: u64) -> bool {
    OPTIONS.iter().any(|(name, form, _)| *name == key && matches!(form, Form::Integer(least, largest, _) if (*least..=*largest).contains(&value)))
}

pub fn command_line_integer<T: std::str::FromStr + Into<u64> + Copy>(key: &str, value: &str) -> std::result::Result<T, String> {
    match value.parse::<T>() {
        Ok(integer) if allows(key, integer.into()) => Ok(integer),
        _ => {
            let (_, form, example) = OPTIONS.iter().find(|(name, ..)| *name == key).expect("a known option");
            Err(format!("The option --{key} must {}. Example: --{key} {example}.", form.text()))
        }
    }
}

pub(crate) fn distance(key: &str, name: &str) -> usize {
    let mut row: Vec<_> = (0..=name.len()).collect();
    for byte in key.bytes() {
        let mut previous = row[0];
        row[0] += 1;
        for (index, other) in name.bytes().enumerate() {
            let next = (row[index].min(row[index + 1]) + 1).min(previous + usize::from(!byte.eq_ignore_ascii_case(&other)));
            previous = std::mem::replace(&mut row[index + 1], next);
        }
    }
    row[name.len()]
}

fn invalid(key: &str) -> String {
    if let Some((_, form, example)) = OPTIONS.iter().find(|(name, ..)| *name == key) {
        return format!(r#"The option "{key}" must {}. Example: {{"{key}": {example}}}."#, form.text());
    }
    let nearest = OPTIONS.iter().filter(|(name, ..)| name.len().abs_diff(key.len()) <= 2).map(|(name, _, example)| (distance(key, name), name, example)).min();
    if let Some((0..=2, name, example)) = nearest {
        return format!(r#"The option {key:?} is not known. Use "{name}". Example: {{"{name}": {example}}}."#);
    }
    format!("The option {key:?} is not known. Remove it or use an option from docs/usage.md.")
}

const OBJECT: &str = r#"The options file must contain one JSON object. Example: {"engine": "model"}."#;

struct UniqueKeys;

impl<'de> Deserialize<'de> for UniqueKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueKeys)
    }
}

impl<'de> serde::de::Visitor<'de> for UniqueKeys {
    type Value = UniqueKeys;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> std::result::Result<Self, A::Error> {
        let mut keys = std::collections::HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if keys.contains(&key) {
                return Err(serde::de::Error::custom(key));
            }
            map.next_value::<UniqueKeys>()?;
            keys.insert(key);
        }
        Ok(self)
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut items: A) -> std::result::Result<Self, A::Error> {
        while items.next_element::<UniqueKeys>()?.is_some() {}
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_unit<E>(self) -> std::result::Result<Self, E> {
        Ok(self)
    }
}

impl ModelOptions {
    pub(crate) fn is_without_failures(&self) -> bool {
        self.failures_omitted && self.failures.is_empty()
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        if let Err(error) = serde_json::from_slice::<UniqueKeys>(bytes)
            && error.is_data()
        {
            let text = error.to_string();
            let key = text.rsplit_once(" at line ").map_or(text.as_str(), |(key, _)| key);
            return Err(Error::Project(format!("The options have the key {key} twice at line {}. Give each key once.", error.line())));
        }
        let options: Self = serde_json::from_slice(bytes).map_err(|error| {
            if error.is_data() {
                Error::Project(error.to_string())
            } else if let Some(nested) = nested_json(&error, "The options file") {
                nested
            } else {
                Error::Project(format!("Check the JSON at line {}, column {}. {OBJECT}", error.line(), error.column().max(1)))
            }
        })?;
        if matches!(&options.arguments, Arguments::Named(tuples) if tuples.is_empty()) {
            return Err(Error::Project(invalid("arguments")));
        }
        Ok(options)
    }

    pub fn operation<'a, T>(&self, map: &'a IndexMap<String, T>, name: &str) -> Option<&'a T> {
        let matcher = |name: &str| name.rsplit('.').next().unwrap_or(name).to_string();
        map.get(name).or_else(|| self.matcher_keys.then(|| map.iter().find(|(key, _)| matcher(key) == matcher(name)).map(|(_, value)| value)).flatten())
    }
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
            engine: Engine::Model,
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
            only_checks: None,
            matcher_keys: false,
        }
    }
}
