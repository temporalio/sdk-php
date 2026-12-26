use crate::model::code::{Act, Code, StepId};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Memory {
    names: BTreeMap<String, usize>,
    keys: BTreeMap<String, usize>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Toucher {
    Condition(String),
    Step(StepId),
}

impl Memory {
    pub fn of(code: &Code, reached: &BTreeSet<StepId>) -> Self {
        let mut touchers: BTreeMap<&str, BTreeSet<Toucher>> = BTreeMap::new();
        let mut read = BTreeSet::new();
        let mut read_again = BTreeSet::new();
        let mut askers: BTreeMap<&str, usize> = BTreeMap::new();
        for step in reached {
            let (names, toucher) = match &code.steps[*step].act {
                Act::Choose(condition) => {
                    let times = if code.can_run_again(*step) { 2 } else { 1 };
                    *askers.entry(&condition.key).or_default() += times;
                    read.extend(&condition.names);
                    let toucher = Toucher::Condition(condition.key.clone());
                    (&condition.names, toucher)
                }
                Act::Until { names, .. } => {
                    read.extend(names);
                    if code.can_run_again(*step) {
                        read_again.extend(names);
                    }
                    (names, Toucher::Step(*step))
                }
                Act::Write(names) => (names, Toucher::Step(*step)),
                _ => continue,
            };
            for name in names {
                touchers.entry(name).or_default().insert(toucher.clone());
            }
        }
        let matters = |name: &&str| {
            let name = name.to_string();
            read_again.contains(&name)
                || (read.contains(&name) && touchers[name.as_str()].len() > 1)
        };
        let names = touchers.keys().copied().filter(matters);
        let keys = askers.iter().filter(|(_, times)| **times > 1);
        Self {
            names: numbered(names),
            keys: numbered(keys.map(|(key, _)| *key)),
        }
    }

    pub fn condition(&self, key: &str) -> Option<usize> {
        self.keys.get(key).copied()
    }

    pub fn names(&self, names: &[String]) -> BTreeSet<usize> {
        let names = names.iter().filter_map(|name| self.names.get(name));
        names.copied().collect()
    }

    pub fn conditions(&self) -> usize {
        self.keys.len()
    }

    pub fn conditions_with(&self, code: &Code, names: &[String]) -> BTreeSet<usize> {
        let reads = |act: &Act| match act {
            Act::Choose(condition) if condition.names.iter().any(|name| names.contains(name)) => {
                self.condition(&condition.key)
            }
            _ => None,
        };
        code.steps
            .iter()
            .filter_map(|step| reads(&step.act))
            .collect()
    }
}

fn numbered<'n>(names: impl Iterator<Item = &'n str>) -> BTreeMap<String, usize> {
    let names = names.enumerate();
    names
        .map(|(index, name)| (name.to_string(), index + 1))
        .collect()
}
