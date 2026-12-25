use crate::ast::{Expr, Node};
use crate::compiler::{constant_interval, seconds_interval};
use crate::implementation::Thrown;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Operation {
    #[default]
    Activity,
    Local,
    Child,
    Nexus,
    External,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Attempts {
    #[default]
    Default,
    Unlimited,
    Exactly(i64),
    Unknown,
}

impl Attempts {
    pub fn of(attempts: Option<Option<i64>>) -> Self {
        match attempts {
            None => Self::Unknown,
            Some(Some(count)) if count > 0 => Self::Exactly(count),
            Some(_) => Self::Unlimited,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    pub operation: Operation,
    pub timeouts: BTreeMap<String, Option<i128>>,
    pub attempts: Attempts,
    pub final_exceptions: Vec<Option<String>>,
    pub thrown: Thrown,
}

impl Limits {
    pub fn unknown() -> Self {
        let names = ["Heartbeat", "ScheduleToClose", "ScheduleToStart", "StartToClose", "WorkflowExecution", "WorkflowRun"];

        Self { timeouts: names.map(|name| (name.into(), None)).into(), attempts: Attempts::Unknown, ..Self::default() }
    }

    pub fn set(&mut self, name: &str, duration: Option<i128>) {
        if duration == Some(0) {
            self.timeouts.remove(name);
        } else {
            self.timeouts.insert(name.into(), duration);
        }
    }

    pub fn joined(&self, other: &Self) -> Self {
        let names: BTreeSet<_> = self.timeouts.keys().chain(other.timeouts.keys()).collect();
        let same = |name: &String| self.timeouts.get(name).filter(|duration| other.timeouts.get(name) == Some(duration)).copied().flatten();

        Self {
            operation: self.operation,
            timeouts: names.into_iter().map(|name| (name.clone(), same(name))).collect(),
            attempts: if self.attempts == other.attempts { self.attempts } else { Attempts::Unknown },
            final_exceptions: if self.final_exceptions == other.final_exceptions { self.final_exceptions.clone() } else { vec![None] },
            thrown: self.thrown.clone(),
        }
    }

    pub fn of_any_implementation(&self) -> Self {
        Self { thrown: Thrown::default(), ..self.clone() }
    }

    pub fn get(&self, name: &str) -> Option<i128> {
        self.timeouts.get(name).copied().flatten()
    }

    pub fn unknown_options(&self) -> Vec<String> {
        let timeouts = self.timeouts.iter().filter(|(_, duration)| duration.is_none()).map(|(name, _)| format!("with{name}Timeout()"));
        let attempts = (self.attempts == Attempts::Unknown).then(|| "withMaximumAttempts()".into());

        timeouts.chain(attempts).collect()
    }

    pub fn concrete(&self) -> Vec<Self> {
        let attempts = match self.attempts {
            Attempts::Unknown => vec![Attempts::Default, Attempts::Unlimited, Attempts::Exactly(1), Attempts::Exactly(2)],
            known => vec![known],
        };
        let mut result: Vec<_> = attempts.into_iter().map(|attempts| Self { attempts, ..self.clone() }).collect();
        let values = self.values();
        for (name, _) in self.timeouts.iter().filter(|(_, duration)| duration.is_none()) {
            let with = |limits: &Self, value| {
                let mut limits = limits.clone();
                limits.set(name, Some(value));

                limits
            };
            result = result.iter().flat_map(|limits| values.iter().map(|value| with(limits, *value))).collect();
        }
        if result.len() > 1 {
            result.retain(Self::is_accepted);
        }

        result
    }

    fn values(&self) -> BTreeSet<i128> {
        let known: Vec<_> = self.timeouts.values().copied().flatten().collect();
        let largest = known.iter().copied().max().unwrap_or(1);

        known.into_iter().chain([0, 1, 2, largest * 2, largest * 4]).collect()
    }

    fn is_accepted(&self) -> bool {
        !matches!(self.operation, Operation::Activity | Operation::Local) || self.get("StartToClose").or(self.get("ScheduleToClose")).is_some()
    }
}

pub fn timeout_name(option: &str) -> Option<&str> {
    option.strip_prefix("with").and_then(|name| name.strip_suffix("Timeout")).filter(|name| *name != "WorkflowTask")
}

pub fn duration(project: &Project, value: &Expr, scope: &str) -> Option<i128> {
    constant_interval(value).or_else(|| {
        let known = project.evaluate(value, scope).ok()?;
        match known.as_str() {
            Some(text) => constant_interval(&Expr { at: value.at.clone(), node: Node::String(text.into()) }),
            None => known.as_i64().map(seconds_interval),
        }
    })
}
