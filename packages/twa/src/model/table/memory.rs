use crate::model::code::{Act, Code, StepId};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Memory {
    names: BTreeMap<String, usize>,
    keys: BTreeMap<String, usize>,
    gates: BTreeMap<StepId, Gate>,
}

struct Gate {
    number: usize,
    openers: BTreeSet<StepId>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Toucher {
    Condition(String),
    Step(StepId),
}

impl Memory {
    pub fn of(code: &Code, reached: &BTreeSet<StepId>, idle: &BTreeSet<StepId>) -> Self {
        let mut touchers: BTreeMap<&str, BTreeSet<Toucher>> = BTreeMap::new();
        let mut read = BTreeSet::new();
        let mut askers: BTreeMap<&str, usize> = BTreeMap::new();
        for step in reached.difference(idle) {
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
                    (names, Toucher::Step(*step))
                }
                Act::Write(names) | Act::Learn(names) => (names, Toucher::Step(*step)),
                _ => continue,
            };
            for name in names {
                touchers.entry(name).or_default().insert(toucher.clone());
            }
        }
        let matters = |name: &&str| {
            let name = name.to_string();
            read.contains(&name) && touchers[name.as_str()].len() > 1
        };
        let names = numbered(touchers.keys().copied().filter(matters));
        let keys = askers.iter().filter(|(_, times)| **times > 1);
        Self {
            gates: gates(code, reached, names.len()),
            names,
            keys: numbered(keys.map(|(key, _)| *key)),
        }
    }

    pub fn gate(&self, step: StepId) -> Option<usize> {
        self.gates.get(&step).map(|gate| gate.number)
    }

    pub fn gates(&self) -> BTreeSet<usize> {
        self.gates.values().map(|gate| gate.number).collect()
    }

    pub fn opened_by(&self, step: StepId) -> BTreeSet<usize> {
        let gates = self.gates.values();
        let gates = gates.filter(|gate| gate.openers.contains(&step));
        gates.map(|gate| gate.number).collect()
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

fn gates(code: &Code, reached: &BTreeSet<StepId>, names: usize) -> BTreeMap<StepId, Gate> {
    let waits = reached
        .iter()
        .filter_map(|step| match &code.steps[*step].act {
            Act::Until { names, timer: None } => Some((*step, names)),
            _ => None,
        });
    let gates = waits.enumerate().map(|(index, (step, read))| {
        let number = names + index + 1;
        let openers = openers(code, reached, read);
        (step, Gate { number, openers })
    });
    gates.collect()
}

fn openers(code: &Code, reached: &BTreeSet<StepId>, read: &[String]) -> BTreeSet<StepId> {
    let has = |names: &[String]| names.iter().any(|name| read.contains(name));
    let steps = |is_an_opener: &dyn Fn(&Act) -> bool| {
        let steps = reached.iter().copied();
        let steps = steps.filter(|step| is_an_opener(&code.steps[*step].act));
        steps.collect::<BTreeSet<_>>()
    };
    let learns = steps(&|act| matches!(act, Act::Learn(names) if has(names)));
    let writes = steps(&|act| matches!(act, Act::Write(names) if has(names)));
    let places: BTreeSet<_> = writes.iter().map(|step| code.steps[*step].place).collect();
    if places.len() > 1 {
        return learns;
    }
    learns.into_iter().chain(writes).collect()
}

fn numbered<'n>(names: impl Iterator<Item = &'n str>) -> BTreeMap<String, usize> {
    let names = names.enumerate();
    names
        .map(|(index, name)| (name.to_string(), index + 1))
        .collect()
}
