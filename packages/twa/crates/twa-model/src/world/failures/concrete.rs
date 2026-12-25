use super::super::implementation::Thrown;
use crate::sdk::{Attempts, Kind};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    None,
    Thrown,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Concrete {
    pub kind: Kind,
    pub timeouts: Vec<i64>,
    pub attempts: Attempts,
    pub listed: Listed,
    pub thrown: Thrown,
}

impl Concrete {
    pub fn get(&self, name: &str) -> Option<i64> {
        let position = self.kind.timeouts().iter().position(|own| *own == name)?;

        Some(self.timeouts[position]).filter(|duration| *duration > 0)
    }

    pub fn is_accepted(&self) -> bool {
        !matches!(self.kind, Kind::Activity | Kind::LocalActivity) || self.get("startToCloseTimeout").or(self.get("scheduleToCloseTimeout")).is_some()
    }
}

pub fn different(all: &[Concrete]) -> String {
    let names: BTreeSet<_> = all.iter().flat_map(|own| own.kind.timeouts()).collect();
    let mut different: Vec<_> = names.into_iter().filter(|name| all.iter().any(|own| own.get(name) != all[0].get(name))).map(|name| setter(name)).collect();
    if all.iter().any(|own| own.attempts != all[0].attempts) {
        different.push(setter("maximumAttempts"));
    }
    if all.iter().any(|own| own.listed != all[0].listed) {
        different.push(setter("nonRetryableExceptions"));
    }

    different.join(" and ")
}

fn setter(name: &str) -> String {
    format!("with{}{}()", name[..1].to_uppercase(), &name[1..])
}
