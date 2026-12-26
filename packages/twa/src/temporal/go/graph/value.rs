use super::id;
use crate::graph::{FunctionId, ParameterId, Target};
use crate::ir::{Ir, Unknown, Value};
use crate::temporal::go::replay::reason_not_known;
use crate::temporal::go::{is_clean, is_closed};

const NO_TYPE: &str = "no type has the methods of the interface";

pub struct Values<'i> {
    ir: &'i Ir,
    has_no_rows: Vec<bool>,
}

impl<'i> Values<'i> {
    pub fn new(ir: &'i Ir) -> Self {
        let functions = ir.functions.iter();
        let has_no_rows = functions.map(|it| is_closed(&it.package) || is_clean(&it.name));
        Self {
            ir,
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
        let mut results = value.results.iter();
        let is_known = results.all(|(function, _)| self.has_no_rows(id(*function)));
        let result = (!is_known).then_some(Unknown::Result);
        let target = Target {
            parameters: parameters.collect(),
            unknown: value.unknown.or(result).map(Unknown::reason),
            ..Target::default()
        };
        let functions = value
            .functions
            .iter()
            .map(|function| self.function(*function));
        functions.fold(target, Target::join)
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
