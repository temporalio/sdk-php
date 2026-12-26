use super::id;
use super::library::Library;
use super::value::Values;
use crate::graph::{Argument, Call, Target};
use crate::ir::{self, Ir, Origin, Stored, Value};
use crate::temporal::go::is_closed;
use std::collections::HashSet;

const DOES_NOT_COMPILE: &str = "its package has an error, and Go does not compile it";

pub fn calls(ir: &Ir, values: &Values) -> Vec<Call> {
    let has_rows = |caller: u32, ignored: bool| !ignored && !values.has_no_rows(id(caller));
    let calls = ir
        .calls
        .iter()
        .filter(|call| has_rows(call.caller, call.ignored));
    let library = Library::new(ir);
    let calls = calls.filter_map(|call| {
        let origin = ir.functions[call.caller as usize].origin;
        let call = call_with(call, |value| {
            library.target_in(origin, values.target(value))
        });
        match origin {
            Origin::Own | Origin::Module => Some(call),
            Origin::Standard => in_the_standard_library(call),
        }
    });
    let given = ir.stored.iter().filter(|stored| {
        let package = stored.package.as_deref();
        package.is_some_and(is_closed) && has_rows(stored.caller, stored.ignored)
    });
    let given = given.map(|stored| call_of_a_field(stored, values));
    calls.chain(given).chain(rows_of_errors(ir)).collect()
}

fn call_of_a_field(stored: &Stored, values: &Values) -> Call {
    Call {
        caller: id(stored.caller),
        site: 0,
        name: "a function that it gives to the SDK".to_string(),
        line: stored.line,
        target: values.target(&stored.value),
        arguments: vec![],
    }
}

fn call_with(call: &ir::Call, target: impl Fn(&Value) -> Target) -> Call {
    let arguments = call.arguments.iter().map(|argument| Argument {
        position: argument.position,
        value: target(&argument.value),
    });
    Call {
        caller: id(call.caller),
        site: 0,
        name: call.name.clone(),
        line: call.line,
        target: target(&call.target),
        arguments: arguments.collect(),
    }
}

fn in_the_standard_library(mut call: Call) -> Option<Call> {
    call.arguments.retain(|it| is_one_function(&it.value));
    is_one_function(&call.target).then_some(call)
}

fn is_one_function(target: &Target) -> bool {
    target.unknown.is_none() && target.functions.len() + target.parameters.len() == 1
}

fn rows_of_errors(ir: &Ir) -> impl Iterator<Item = Call> {
    let packages = ir.errors.iter().map(|error| error.package.as_str());
    let packages: HashSet<_> = packages.collect();
    let functions = (0..).zip(&ir.functions);
    let functions = functions.filter(move |(_, function)| {
        function.origin != Origin::Standard && packages.contains(function.package.as_str())
    });
    functions.map(|(row, function)| Call {
        caller: id(row),
        site: 0,
        name: function.name.clone(),
        line: function.line,
        target: Target::unknown(DOES_NOT_COMPILE),
        arguments: vec![],
    })
}
