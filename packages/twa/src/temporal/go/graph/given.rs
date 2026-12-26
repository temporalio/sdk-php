use super::value::Values;
use crate::graph::{Call, FunctionId, ParameterId, Target};
use crate::ir::Ir;
use crate::temporal::go::does_not_run;
use std::collections::BTreeSet;

pub fn calls_of_given_functions(ir: &Ir, values: &Values, calls: &[Call]) -> Vec<Call> {
    let runs_what_it_gets = |function: &FunctionId| {
        values.has_no_rows(*function) && !does_not_run(&ir.functions[function.row()].name)
    };
    let mut given = BTreeSet::new();
    for call in calls {
        let functions = call.target.functions.iter();
        for function in functions.filter(|function| runs_what_it_gets(function)) {
            let positions = call.arguments.iter().map(|argument| argument.position);
            given.extend(positions.map(|position| (*function, position)));
        }
    }
    let calls = given.into_iter().map(|(function, position)| Call {
        caller: function,
        site: 0,
        name: "a function that it gets".to_string(),
        line: ir.functions[function.row()].line,
        target: Target::parameter(ParameterId { function, position }),
        arguments: vec![],
    });
    calls.collect()
}
