use super::method::Method;
use super::{
    activity, carbon, child, external, failure, internal, logger, nexus, promise, react, register, scope, search_attributes, timer_options, values, workflow,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;
use twa_ir::graph::{Meaning, Row};

const FIRST: usize = 10_000_000;

static GROUPS: [&[Method]; 17] = [
    activity::METHODS,
    carbon::METHODS,
    child::METHODS,
    external::METHODS,
    failure::GETTERS,
    failure::METHODS,
    internal::METHODS,
    logger::METHODS,
    nexus::METHODS,
    promise::METHODS,
    react::METHODS,
    register::METHODS,
    scope::METHODS,
    search_attributes::METHODS,
    timer_options::METHODS,
    values::METHODS,
    workflow::METHODS,
];

static NUMBERS: LazyLock<HashMap<&'static str, (usize, &'static Method)>> =
    LazyLock::new(|| methods().enumerate().map(|(position, method)| (method.name, (FIRST + position, method))).collect());

pub fn methods() -> impl Iterator<Item = &'static Method> {
    GROUPS.iter().copied().flatten()
}

pub fn method(name: &str) -> Option<&'static Method> {
    NUMBERS.get(name).map(|(_, method)| *method)
}

pub fn row(name: &str) -> Option<Rc<Row>> {
    let (number, method) = NUMBERS.get(name)?;

    Some(Rc::new(Row { number: *number, name: name.into(), meaning: Meaning::Other, fold: method.fold, can_throw: method.fold.is_none() }))
}
