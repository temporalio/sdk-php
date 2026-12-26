use super::id;
use super::returned::Returned;
use crate::graph::{FunctionId, ParameterId, Target};
use crate::ir::{Ir, Unknown, Value};
use crate::temporal::go::replay::reason_not_known;
use crate::temporal::go::{is_clean, is_closed};
use std::collections::BTreeSet;

pub const NO_TYPE: &str = "no type has the methods of the interface";

pub struct Values<'i> {
    ir: &'i Ir,
    returned: Returned<'i>,
    has_no_rows: Vec<bool>,
}

impl<'i> Values<'i> {
    pub fn new(ir: &'i Ir) -> Self {
        let functions = ir.functions.iter();
        let has_no_rows = functions.map(|it| is_closed(&it.package) || is_clean(&it.name));
        Self {
            ir,
            returned: Returned::new(ir),
            has_no_rows: has_no_rows.collect(),
        }
    }

    pub fn has_no_rows(&self, function: FunctionId) -> bool {
        self.has_no_rows[function.row()]
    }

    pub fn target(&self, value: &Value) -> Target {
        let parameters = value.parameters.iter();
        let parameters = parameters.map(|(function, position)| ParameterId {
            function: id(*function),
            position: *position,
        });
        let target = Target {
            parameters: parameters.collect(),
            ..Target::default()
        };
        self.without_parameters(value).join(target)
    }

    fn without_parameters(&self, value: &Value) -> Target {
        let mut target = Target::default();
        let mut seen = BTreeSet::new();
        let mut next = vec![value];
        while let Some(value) = next.pop() {
            let functions = value.functions.iter();
            target = functions.fold(target, |target, it| target.join(self.function(*it)));
            target.unknown = target.unknown.or(value.unknown.map(Unknown::reason));
            for (function, position) in &value.results {
                for method in self.methods(*function) {
                    if self.has_no_rows(id(method)) || !seen.insert((method, *position)) {
                        continue;
                    }
                    let returned = self.returned.of((method, *position));
                    let is_known = returned.is_some_and(|it| it.iter().all(has_no_parameters));
                    if !is_known {
                        target.unknown = target.unknown.or(Some(Unknown::Result.reason()));
                    }
                    next.extend(returned.unwrap_or_default());
                }
            }
        }
        target
    }

    fn methods(&self, function: u32) -> Vec<u32> {
        match &self.ir.functions[function as usize].implementations {
            Some(methods) if !self.has_no_rows(id(function)) => methods.clone(),
            _ => vec![function],
        }
    }

    fn function(&self, function: u32) -> Target {
        let record = &self.ir.functions[function as usize];
        if let Some(reason) = reason_not_known(&record.name) {
            return Target::unknown(reason);
        }
        match &record.implementations {
            Some(_) if self.has_no_rows(id(function)) => Target::function(id(function)),
            Some(methods) if methods.is_empty() => Target::unknown(NO_TYPE),
            Some(methods) => Target::functions(methods.iter().copied().map(id).collect()),
            None => Target::function(id(function)),
        }
    }
}

fn has_no_parameters(value: &&Value) -> bool {
    value.parameters.is_empty()
}
