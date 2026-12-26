mod calls;
mod functions;
mod given;
mod library;
mod returned;
mod value;

use crate::graph::{FunctionId, Graph};
use crate::ir::Ir;
use calls::calls;
use functions::functions;
use given::calls_of_given_functions;
use value::Values;

pub fn graph(ir: &Ir) -> Graph {
    let values = Values::new(ir);
    let mut calls = calls(ir, &values);
    calls.extend(calls_of_given_functions(ir, &values, &calls));
    calls.sort_by_key(|call| (call.caller, call.line));
    for (site, call) in calls.iter_mut().enumerate() {
        call.site = site as u32;
    }
    Graph::new(functions(ir), calls)
}

fn id(function: u32) -> FunctionId {
    FunctionId::new(function as usize)
}
