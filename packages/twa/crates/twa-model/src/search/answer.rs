use super::module::LIMIT;
use serde_json::Value;
use std::collections::BTreeSet;

const FULL_MEMORY: &str = "Java ran out of memory";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Found(String),
    Absent,
    Unknown(Reason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    Bound(BTreeSet<String>),
    States,
    Seconds,
    Class,
    Memory,
    Error(String),
}

impl Answer {
    pub fn of(report: &str, bounds: BTreeSet<String>) -> Self {
        let value: Value = serde_json::from_str(report).unwrap_or_default();
        let message = value["message"].as_str().unwrap_or(report);
        match value["status"].as_str() {
            Some("ok") if !bounds.is_empty() => Self::Unknown(Reason::Bound(bounds)),
            Some("ok") => Self::Absent,
            Some("invariant") if value["name"] == LIMIT => Self::Unknown(Reason::States),
            Some("invariant" | "liveness") => Self::Found(report.into()),
            _ if message.starts_with(FULL_MEMORY) => Self::Unknown(Reason::Memory),
            _ => Self::Unknown(Reason::Error(message.into())),
        }
    }

    pub fn is_decided(&self) -> bool {
        !matches!(self, Self::Unknown(_))
    }
}
