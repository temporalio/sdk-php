use super::borders::Borders;
use super::callees::Callees;
use super::functions::Functions;
use super::site::Site;
use super::types::atoms;
use super::written::Written;
use crate::graph::ParameterId;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::ttype::atomic::TAtomic;

pub fn calls_of_parameters(
    codebase: &CodebaseMetadata,
    functions: &Functions,
    borders: Borders,
) -> Vec<Site> {
    let mut sites = vec![];
    for (name, metadata) in &codebase.function_likes {
        let Some(function) = functions.by_name(name) else {
            continue;
        };
        let place = functions.row(function).place.as_ref();
        let calls_parameters = match place {
            Some(place) => {
                (borders.is_closed)(&place.file) && !(borders.keeps_the_result)(metadata)
            }
            None => metadata.flags.is_built_in(),
        };
        if !calls_parameters {
            continue;
        }
        for (position, parameter) in metadata.parameters.iter().enumerate() {
            if is_callable(parameter) {
                sites.push(Site {
                    caller: function,
                    name: parameter.name.0.to_string(),
                    line: place.map_or(0, |place| place.line),
                    target: Callees::parameter(ParameterId {
                        function,
                        position: position as u32,
                    }),
                    arguments: vec![],
                    written: Written::default(),
                });
            }
        }
    }
    sites
}

fn is_callable(parameter: &FunctionLikeParameterMetadata) -> bool {
    parameter.type_metadata.as_ref().is_some_and(|metadata| {
        atoms(&metadata.type_union)
            .iter()
            .any(|atomic| matches!(atomic, TAtomic::Callable(callable) if !callable.is_closure()))
    })
}
