use super::functions::Functions;
use super::types::atoms;
use crate::graph::{Call, ParameterId, Target};
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::ttype::atomic::TAtomic;

pub fn calls_of_parameters(codebase: &CodebaseMetadata, functions: &Functions) -> Vec<Call> {
    let mut calls = vec![];
    for (name, metadata) in codebase
        .function_likes
        .iter()
        .filter(|(_, metadata)| metadata.flags.is_built_in())
    {
        let Some(function) = functions.by_name(name) else {
            continue;
        };
        for (position, parameter) in metadata.parameters.iter().enumerate() {
            if is_callable(parameter) {
                let target = Target::parameter(ParameterId {
                    function,
                    position: position as u32,
                });
                calls.push(Call {
                    caller: function,
                    line: 0,
                    target,
                    arguments: vec![],
                });
            }
        }
    }
    calls.sort_by_key(|call| call.caller);
    calls
}

fn is_callable(parameter: &FunctionLikeParameterMetadata) -> bool {
    parameter.type_metadata.as_ref().is_some_and(|metadata| {
        atoms(&metadata.type_union)
            .iter()
            .any(|atomic| matches!(atomic, TAtomic::Callable(callable) if !callable.is_closure()))
    })
}
