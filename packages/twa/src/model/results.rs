use super::Results;
use super::alternatives::{alternatives, default_value, object_alternatives, object_default};
use super::constants::{Input, compared_constants, with_constants};
use crate::breadth::Breadth;
use crate::compiler::Compiler;
use crate::error::{Action, Error, Result};
use crate::options::{Alternatives, ModelOptions};
use crate::project::Project;
use crate::property_values::list_value;
use crate::types::{Kind, Type, Types};
use indexmap::{IndexMap, IndexSet};
use serde_json::Value;
use std::collections::HashSet;

pub(super) fn results(
    types: &Types,
    class: &str,
    compiler: &Compiler,
    options: &ModelOptions,
    world: Option<&Results>,
) -> Result<(Results, Vec<String>, Vec<String>)> {
    let (project, unvalued) = (types.project, types.unvalued.borrow());
    let mut named = options.results.keys().chain(options.failures.keys());
    let known = |name: &str| world.map_or_else(|| options.operation(&compiler.results, name).is_some(), |world| options.operation(world, name).is_some());
    let is_external = |name: &String| compiler.externals.contains(name) && !options.results.contains_key(name);
    if let Some(unknown) = named.find(|name| !known(name) && !is_external(name)) {
        let source = if options.results.contains_key(unknown) { "the option results" } else { "the option failures" };
        let names = match world {
            Some(world) => world.keys().map(String::as_str).collect(),
            None => compiler.results.keys().map(String::as_str).collect(),
        };
        return Err(Error::missing(source, "activity or child workflow", unknown, names));
    }

    let mut result = IndexMap::new();
    let mut unknown = vec![];
    let mut assumed = vec![];
    for (name, kinds) in &compiler.results {
        let values = match options.operation(&options.results, name) {
            Some(values) => values.clone(),
            None if kinds.iter().all(|kind| kind.kind == Kind::Opaque) => {
                if unvalued.contains(name)
                    && let Some((at, _)) = compiler.result_sites.iter().find(|(_, site)| site == name)
                {
                    assumed.push(format!(
                        "The tool has no value for the result of {name} in {}. It takes the result as a value that the model does not know.",
                        crate::compiler::place(at)
                    ));
                }
                unknown.push(name.clone());
                continue;
            }
            None if options.alternatives == Some(Alternatives::Types) => {
                let constants = compared_constants(project, class, &compiler.result_sites)?;
                let mut values = vec![];
                for kind in kinds {
                    for value in with_constants(result_alternatives(types, name, kind, options.breadth)?, kind, constants.get(&Input::Result(name.clone()))) {
                        if !values.contains(&value) {
                            values.push(value);
                        }
                    }
                }
                let value_kinds: HashSet<_> = values.iter().filter(|value| !value.is_null()).map(std::mem::discriminant).collect();
                if value_kinds.len() > 1 {
                    return Err(different_result_types(name));
                }
                values
            }
            None => {
                let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
                let defaults: IndexSet<Vec<Value>> = kinds
                    .iter()
                    .map(|kind| chosen_values(types, name, kind))
                    .collect::<Result<Option<_>>>()?
                    .ok_or_else(|| Error::Project(format!("Set the results of {name}. {}", Action::Give(&shape).text())))?;
                match defaults.into_iter().collect::<Vec<_>>().as_slice() {
                    [values] => values.clone(),
                    _ => return Err(different_result_types(name)),
                }
            }
        };
        if values.is_empty() && options.operation(&options.failures, name).is_none_or(Vec::is_empty) {
            let shape = format!("\"results\": {{\"{name}\": [<result>]}} or \"failures\": {{\"{name}\": [\"<message>\"]}}");
            return Err(Error::Project(format!("The operation {name} has no result and no failure. {}", Action::Give(&shape).text())));
        }
        result.insert(name.clone(), values);
    }

    Ok((result, unknown, assumed))
}

pub(crate) fn untyped_child(name: &str) -> String {
    format!(
        "Set the results of {name}. The workflow method of {name} has no #[ReturnType], so the SDK gives the result of the child workflow with no type. Give the option \"results\": {{\"{name}\": [<result>]}}, or add #[ReturnType] to that method."
    )
}

fn different_result_types(name: &str) -> Error {
    let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
    Error::Project(format!("The calls of {name} ask different result types. Set the results of {name}. {}", Action::Give(&shape).text()))
}

pub(crate) fn has_value(project: &Project, name: &str, kind: &Type, options: &ModelOptions) -> Result<bool> {
    let is_widened = options.alternatives == Some(Alternatives::Types) && kind.is(&[Kind::Array, Kind::Enum]);

    Ok(is_widened || default_values(project, name, kind)?.is_some())
}

fn default_values(project: &Project, name: &str, kind: &Type) -> Result<Option<Vec<Value>>> {
    Ok(match (kind.kind, kind.class.as_deref()) {
        (Kind::Bool, Some("true")) => Some(vec![true.into()]),
        (Kind::Bool, Some("false")) => Some(vec![false.into()]),
        (Kind::Bool, _) => Some(vec![true.into(), false.into()]),
        (Kind::Object, Some(class)) => object_default(project, class, false)?.map(|value| vec![value]),
        (kind, _) => default_value(name, kind).map(|value| vec![value]),
    })
}

fn chosen_values(types: &Types, name: &str, kind: &Type) -> Result<Option<Vec<Value>>> {
    let values = match kind.class.as_deref().filter(|_| kind.kind == Kind::Object) {
        Some(class) => Some(object_alternatives(types, class, Breadth::Small)?).filter(|values| !values.is_empty()),
        None => default_values(types.project, name, kind)?,
    };

    Ok(values.map(|values| values.into_iter().chain(kind.nullable.then_some(Value::Null)).collect()))
}

fn result_alternatives(types: &Types, name: &str, kind: &Type, breadth: Breadth) -> Result<Vec<Value>> {
    if kind.kind == Kind::Array && breadth.is_wide() {
        return array_result_alternatives(types, name, kind, breadth);
    }
    let Some(class) = kind.class.as_deref().filter(|_| kind.kind == Kind::Object) else {
        return alternatives(types.project, name, kind, breadth);
    };
    let null = kind.nullable.then_some(Value::Null);

    Ok(null.into_iter().chain(object_alternatives(types, class, breadth)?).collect())
}

fn array_result_alternatives(types: &Types, name: &str, kind: &Type, breadth: Breadth) -> Result<Vec<Value>> {
    let mut values = alternatives(types.project, name, kind, breadth)?;
    let doc = types.documented_results.borrow().get(name).cloned();
    if let (Some(documented), Some(list)) = (doc.map(|doc| list_value(types, name, Some(&doc), breadth)).transpose()?.flatten(), values.last_mut()) {
        *list = documented;
    }

    Ok(values)
}
