mod concrete;
#[cfg(test)]
mod histories;
mod kind;
mod limits;
mod permitted;
mod rows;

use super::asked::Started;
use super::implementation::{Implementations, Thrown};
use crate::export::quoted;
use crate::sdk::Kind as Operation;
use concrete::Concrete;
use kind::Kind;
use limits::cases;
use permitted::permitted;
use std::collections::BTreeSet;
use twa_ir::value::Classes;

pub struct Questions<'q> {
    pub classes: &'q BTreeSet<String>,
    pub details: &'q BTreeSet<&'static str>,
    pub names: &'q dyn Classes,
}

pub fn errors(started: &[&Started], questions: &Questions, implementations: &mut Implementations) -> String {
    let mut groups: Vec<(String, Vec<String>)> = vec![];
    let mut add = |errors: String, key: Option<String>| match groups.iter_mut().find(|(own, _)| *own == errors) {
        Some((_, keys)) => keys.extend(key),
        None => groups.push((errors, key.into_iter().collect())),
    };
    let mut all: Vec<Concrete> = vec![];
    let mut types = BTreeSet::new();
    for own in started {
        let operation = &own.operation;
        let is_activity = matches!(operation.kind, Operation::Activity | Operation::LocalActivity);
        let thrown = if is_activity { implementations.thrown(&own.name) } else { Thrown::default() };
        for case in cases(operation.kind, &operation.limits, &thrown) {
            add(questions.errors(&case.limits), Some(case.key));
            all.extend(case.limits);
        }
        types.extend(thrown.types);
    }
    let other = questions.errors(&all);
    if let [(own, _)] = &groups[..]
        && *own == other
    {
        return other;
    }
    let cases: Vec<_> = groups.iter().map(|(errors, keys)| format!("key \\in {{{}}} -> {errors}", unique(keys).join(", "))).collect();
    let types: Vec<_> = types.iter().map(|name| quoted(name.as_bytes())).collect();

    format!("LET key == Limited(limits, {{{}}}) IN CASE {} [] OTHER -> {other}", types.join(", "), cases.join(" [] "))
}

fn unique(keys: &[String]) -> Vec<&str> {
    let mut keys: Vec<_> = keys.iter().map(String::as_str).collect();
    keys.sort_unstable();
    keys.dedup();

    keys
}

impl Questions<'_> {
    fn errors(&self, limits: &[Concrete]) -> String {
        let mut different: Vec<(Vec<String>, Kind)> = vec![];
        for permitted in permitted(limits) {
            let kind = Kind::of(limits[0].kind, permitted);
            let answer = self.answers(&kind);
            match different.iter_mut().find(|(own, _)| *own == answer) {
                Some((_, own)) => own.or(kind),
                None => different.push((answer, kind)),
            }
        }
        let errors: Vec<_> = different.iter().map(|(_, kind)| kind.text(self.details)).collect();

        format!("{{{}}}", errors.join(", "))
    }

    fn answers(&self, kind: &Kind) -> Vec<String> {
        let own = kind.full_class();
        let classes = self.classes.iter().filter(|class| self.names.is_a(&own, class)).cloned();

        classes.chain(kind.details(self.details).into_iter().map(|(name, value)| format!("{name}={value}"))).collect()
    }
}
