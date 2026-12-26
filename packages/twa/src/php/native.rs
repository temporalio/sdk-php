use super::borders::Borders;
use super::callees::Callees;
use super::filled::Filled;
use super::functions::Functions;
use super::parameter::{takes_a_closure, takes_a_function};
use super::site::Site;
use super::written::Written;
use crate::graph::ParameterId;
use mago_codex::metadata::CodebaseMetadata;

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
            let is_of_a_package = place.is_some();
            if takes_a_function(parameter) || is_of_a_package && takes_a_closure(parameter) {
                sites.push(Site {
                    caller: function,
                    name: parameter.name.0.to_string(),
                    line: place.map_or(0, |place| place.line),
                    range: (0, 0),
                    target: Callees::parameter(ParameterId {
                        function,
                        position: position as u32,
                    }),
                    arguments: vec![],
                    written: Written::default(),
                    filled: Filled::default(),
                });
            }
        }
    }
    sites
}
