use super::id;
use super::value::Values;
use crate::graph::{Argument, Call, Target};
use crate::ir::{self, Ir, Origin, Place, Stored};
use std::collections::HashSet;

const DOES_NOT_COMPILE: &str = "its package has an error, and Go does not compile it";

pub fn calls(ir: &Ir, values: &Values) -> Vec<Call> {
    let has_rows = |caller: u32, ignored: bool| !ignored && !values.has_no_rows(id(caller));
    let calls = ir
        .calls
        .iter()
        .filter(|call| has_rows(call.caller, call.ignored));
    let calls = calls.filter_map(|call| match ir.functions[call.caller as usize].origin {
        Origin::Own | Origin::Module => Some(call_with(call, values, |_| true)),
        Origin::Standard => {
            let call = call_with(call, values, is_one_function);
            is_one_function(&call.target).then_some(call)
        }
    });
    let stored = ir.stored.iter().filter(|stored| {
        let is_own = ir.functions[stored.caller as usize].origin == Origin::Own;
        is_own && has_rows(stored.caller, stored.ignored)
    });
    let stored = stored.filter_map(|stored| row_of_stored(stored, values));
    calls.chain(stored).chain(rows_of_errors(ir)).collect()
}

fn call_with(call: &ir::Call, values: &Values, is_followed: fn(&Target) -> bool) -> Call {
    let arguments = call.arguments.iter().map(|argument| Argument {
        position: argument.position,
        value: values.target(&argument.value),
    });
    Call {
        caller: id(call.caller),
        site: 0,
        name: call.name.clone(),
        line: call.line,
        target: values.target(&call.target),
        arguments: arguments.filter(|it| is_followed(&it.value)).collect(),
    }
}

fn is_one_function(target: &Target) -> bool {
    target.unknown.is_none() && target.functions.len() + target.parameters.len() == 1
}

fn row_of_stored(stored: &Stored, values: &Values) -> Option<Call> {
    let name = match stored.into {
        Place::Field => "a function that it puts into a field",
        Place::Element => "a function that it puts into a list or a map",
        Place::Channel => "a function that it sends to a channel",
        Place::Result => "a function that it returns",
        Place::Value => "a function that it puts behind a pointer",
        Place::Interface => return None,
    };
    Some(Call {
        caller: id(stored.caller),
        site: 0,
        name: name.to_string(),
        line: stored.line,
        target: Target {
            functions: values.target(&stored.value).functions,
            ..Target::nothing()
        },
        arguments: vec![],
    })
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
