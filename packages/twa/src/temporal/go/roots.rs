use crate::graph::FunctionId;
use crate::ir::{Function, Ir, Origin};
use crate::program::Workflows;
use std::collections::{BTreeMap, BTreeSet};

const CONTEXTS: [&str; 2] = [
    "go.temporal.io/sdk/workflow.Context",
    "go.temporal.io/sdk/internal.Context",
];

pub fn workflows(ir: &Ir) -> Workflows {
    let functions = ir.functions.iter().enumerate();
    let roots = functions.filter(|(_, function)| is_a_root(function));
    let roots = roots.map(|(row, _)| FunctionId::new(row));
    let roots: BTreeMap<_, _> = roots.map(|row| (row, BTreeSet::from([row]))).collect();
    Workflows {
        count: roots.len(),
        roots,
    }
}

fn is_a_root(function: &Function) -> bool {
    let is_own = function.origin == Origin::Own;
    let has_a_name = function.container.is_none() && function.implementations.is_none();
    let first = function.parameters.first();
    let mut names = first.into_iter().flatten();
    is_own && has_a_name && names.any(|name| CONTEXTS.contains(&name.as_str()))
}
