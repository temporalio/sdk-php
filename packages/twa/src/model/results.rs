use super::Results;
use super::alternatives::{alternatives, default_value, object_alternatives, object_default};
use super::constants::{Input, compared_constants, with_constants};
use crate::ast::Hint;
use crate::breadth::Breadth;
use crate::compiler::Compiler;
use crate::error::{Action, Error, Result};
use crate::model::alternatives::largest_cases;
use crate::options::{Alternatives, ModelOptions};
use crate::project::Project;
use crate::property_values::element_value;
use crate::property_values::list_value;
use crate::types::{Kind, Type, Types};
use crate::unknown_data::unknown_elements;
use crate::unknown_data::unknown_value;
use crate::unknown_data::without_texts;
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
            None if kinds.iter().all(|kind| kind.kind == Kind::Opaque && !(kind.nullable && kind.tells_null())) => {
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
                    if kind.kind == Kind::String && !constants.contains_key(&Input::Result(name.clone())) && !compiler.backing_values.contains_key(name) {
                        types.learn_result(name);
                    }
                    for value in with_constants(result_alternatives(types, name, kind, options.breadth)?, kind, constants.get(&Input::Result(name.clone()))) {
                        if !values.contains(&value) {
                            values.push(value);
                        }
                    }
                }
                let value_kinds: HashSet<_> = values.iter().filter(|value| !value.is_null()).map(std::mem::discriminant).collect();
                if value_kinds.len() > 1 && kinds.iter().any(|kind| kind.kind != Kind::Array) {
                    return Err(different_result_types(name));
                }
                let Some(known) = compiler.backing_values.get(name) else {
                    result.insert(name.clone(), values);
                    continue;
                };
                let kept = values.into_iter().filter(|value| known.others || value.is_null());
                kept.chain(largest_cases(known.values.iter().cloned().collect())).collect::<IndexSet<_>>().into_iter().collect()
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
        (Kind::Object, Some(class)) => object_default(project, class)?.map(|value| vec![value]),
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
    if kind.kind == Kind::Opaque && kind.class.as_deref() == Some("string") {
        return Ok(kind.nullable.then_some(Value::Null).into_iter().chain([unknown_value()]).collect());
    }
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
    let documented = match &doc {
        Some(shape @ Hint::Shape(_)) => element_value(types, name, shape, breadth)?,
        Some(doc) => list_value(types, name, Some(doc), breadth)?.filter(|_| !matches!(doc, Hint::Name(_))),
        None => None,
    };
    if let Some(list) = values.last_mut() {
        *list = documented.map_or_else(|| unknown_elements(list), |documented| without_texts(&documented));
    }

    Ok(values)
}
