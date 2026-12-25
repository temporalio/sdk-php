use super::super::implementation::Thrown;
use super::concrete::{Concrete, Listed};
use crate::sdk::{Attempts, Kind, Limits};
use std::collections::BTreeSet;

const MOST_KEYS: usize = 256;
const UNKNOWN: &str = "Opaque";

#[derive(Clone)]
struct Choice<T> {
    key: String,
    values: Vec<T>,
}

pub struct Case {
    pub key: String,
    pub limits: Vec<Concrete>,
}

pub fn cases(kind: Kind, limits: &Limits, thrown: &Thrown) -> Vec<Case> {
    let timeouts: Vec<_> = kind.timeouts().iter().map(|name| durations(name, limits)).collect();
    let (attempts, listed) = (attempts(limits), listed(limits, thrown));
    let count: usize = timeouts.iter().map(Vec::len).chain([attempts.len(), listed.len()]).product();
    let mut rows = vec![vec![]];
    for choices in timeouts {
        rows = every(&rows, &if count > MOST_KEYS { joined(choices) } else { choices });
    }
    let (attempts, listed) = if count > MOST_KEYS { (joined(attempts), joined(listed)) } else { (attempts, listed) };
    let mut cases = vec![];
    for row in &rows {
        for attempts in &attempts {
            cases.extend(listed.iter().map(|listed| case((kind, thrown), row, attempts, listed)));
        }
    }

    cases
}

fn every(rows: &[Vec<Choice<i64>>], choices: &[Choice<i64>]) -> Vec<Vec<Choice<i64>>> {
    let with = |row: &Vec<Choice<i64>>, choice: &Choice<i64>| row.iter().chain([choice]).cloned().collect();

    rows.iter().flat_map(|row| choices.iter().map(|choice| with(row, choice)).collect::<Vec<_>>()).collect()
}

fn case((kind, thrown): (Kind, &Thrown), row: &[Choice<i64>], attempts: &Choice<Attempts>, listed: &Choice<Listed>) -> Case {
    let timeouts = row.iter().fold(vec![vec![]], |all: Vec<Vec<i64>>, choice| {
        let with = |own: &Vec<i64>, value: &i64| own.iter().chain([value]).copied().collect();

        all.iter().flat_map(|own| choice.values.iter().map(|value| with(own, value)).collect::<Vec<_>>()).collect()
    });
    let mut limits = vec![];
    for timeouts in timeouts {
        for attempts in &attempts.values {
            let own = |listed: &Listed| Concrete { kind, timeouts: timeouts.clone(), attempts: *attempts, listed: *listed, thrown: thrown.clone() };
            limits.extend(listed.values.iter().map(own));
        }
    }
    if limits.iter().any(Concrete::is_accepted) {
        limits.retain(Concrete::is_accepted);
    }
    let keys: String = row.iter().map(|choice| format!(", {}", choice.key)).collect();

    Case { key: format!("<<\"{kind:?}\"{keys}, {}, {}>>", attempts.key, listed.key), limits }
}

fn joined<T: Clone>(choices: Vec<Choice<T>>) -> Vec<Choice<T>> {
    vec![Choice { key: UNKNOWN.into(), values: choices.into_iter().flat_map(|choice| choice.values).collect() }]
}

fn known<T>(key: impl ToString, value: T) -> Choice<T> {
    Choice { key: key.to_string(), values: vec![value] }
}

fn durations(name: &str, limits: &Limits) -> Vec<Choice<i64>> {
    match limits.timeouts.get(name) {
        None => vec![known(0, 0)],
        Some(Some(values)) => values.iter().map(|value| known(value, *value)).collect(),
        Some(None) => vec![Choice { key: UNKNOWN.into(), values: any_duration(limits).into_iter().collect() }],
    }
}

fn any_duration(limits: &Limits) -> BTreeSet<i64> {
    let known: Vec<_> = limits.timeouts.values().flatten().flatten().copied().collect();
    let largest = known.iter().copied().max().unwrap_or(1).max(1);

    known.into_iter().chain([0, 1, 2, largest * 2, largest * 4]).collect()
}

fn attempts(limits: &Limits) -> Vec<Choice<Attempts>> {
    let choice = |attempts: &Attempts| match attempts {
        Attempts::Default => known("Null", *attempts),
        Attempts::Unlimited => known(0, *attempts),
        Attempts::Exactly(count) => known(count, *attempts),
    };
    let any = [Attempts::Default, Attempts::Unlimited, Attempts::Exactly(1), Attempts::Exactly(2)];

    match &limits.attempts {
        Some(attempts) => attempts.iter().map(choice).collect(),
        None => [UNKNOWN, "0"].map(|key| Choice { key: key.into(), values: any.into() }).into(),
    }
}

fn listed(limits: &Limits, thrown: &Thrown) -> Vec<Choice<Listed>> {
    let names = &limits.final_exceptions;
    let is_thrown = |name: &Option<String>| name.as_ref().is_some_and(|name| thrown.types.contains(name));
    let mut choices = vec![known("\"none\"", Listed::None)];
    if names.iter().any(is_thrown) {
        choices.push(known("\"thrown\"", Listed::Thrown));
    }
    if !names.iter().all(is_thrown) {
        choices.push(known("\"other\"", Listed::Other));
    }
    if names.contains(&None) {
        choices.push(Choice { key: UNKNOWN.into(), values: vec![Listed::Other] });
    }

    choices
}
