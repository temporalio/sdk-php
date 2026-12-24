use super::alternatives::{alternatives, default_value, elements, largest_cases, object_default};
use super::constants::{Input, compared_constants, with_constants};
use crate::ast::{ClassKind, Function, Hint, Node};
use crate::breadth::Breadth;
use crate::error::{Error, Result};
use crate::options::{Alternatives, Arguments, Engine, ModelOptions};
use crate::project::{Project, is_dynamic_start};
use crate::property_values::{has_element, object_values};
use crate::types::{Kind, Types};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::HashSet;

pub(crate) fn workflow_arguments(project: &Project, class: &str, options: &ModelOptions, engine: Engine) -> Result<Arguments> {
    arguments_of(&Types::new(project, options), class, options, engine)
}

fn start_variants(class: &str, method: &Function, types: &Types, values: Vec<Value>, breadth: Breadth) -> Result<Arguments> {
    let project = types.project;
    let constants = compared_constants(project, class, &[])?;
    let mut tuples = IndexMap::new();
    for (index, parameter) in method.parameters.iter().enumerate().take(values.len()) {
        let kind = types.declared(parameter.hint.as_ref())?;
        let added = match (kind.kind, kind.class.as_deref()) {
            (Kind::Enum, Some(enumeration)) if breadth.is_wide() => {
                largest_cases(project.cases(enumeration)?).iter().map(|case| json!({"name": case["name"]})).collect()
            }
            (Kind::Array, _) if breadth.is_wide() => vec![elements(project, &parameter.name, &kind, breadth)?],
            (Kind::Int, _) if breadth.is_wide() => alternatives(project, &parameter.name, &kind, breadth)?,
            (Kind::Object, Some(object)) if breadth.is_wide() && project.is_own(object) => match object_default(project, object, false)? {
                Some(base) => object_values(types, object, base, &types.reads.vary(project, object)?, breadth)?,
                None => vec![],
            },
            (Kind::Bool | Kind::String, _) if breadth.is_wide() && (kind.nullable || kind.kind == Kind::Bool) => {
                alternatives(project, &parameter.name, &kind, breadth)?
            }
            _ => vec![],
        };
        for constant in with_constants(added, &kind, constants.get(&Input::Argument(method.name.clone(), index))) {
            if constant != values[index] {
                let mut changed = values.clone();
                changed[index] = constant;
                tuples.insert(format!("Start{}", tuples.len() + 1), changed);
            }
        }
    }
    if tuples.is_empty() {
        return Ok(Arguments::List(values));
    }
    tuples.insert_before(0, "Start0".into(), values);

    Ok(Arguments::Named(tuples))
}

pub(crate) fn argument_value(
    project: &Project,
    types: &Types,
    name: &str,
    hint: Option<&Hint>,
    takes_null: bool,
    active: &mut HashSet<String>,
) -> Result<Option<Value>> {
    let class = match hint {
        Some(Hint::Nullable(_)) if takes_null => return Ok(Some(Value::Null)),
        Some(Hint::Nullable(inner)) => return Ok(argument_value(project, types, name, Some(inner), takes_null, active)?.map(|_| Value::Null)),
        Some(Hint::Name(kind)) if kind == "float" => return Ok(Some(1.0.into())),
        Some(Hint::Name(kind)) if kind == "false" => return Ok(Some(false.into())),
        Some(Hint::Name(class)) => class,
        _ => return Ok(None),
    };
    let kind = types.named(class)?.kind;
    if kind == Kind::Array {
        return Ok(Some(Value::Array(vec![])));
    }
    if !project.is_own(class) {
        return Ok(default_value(name, kind));
    }
    let definition = project.class(class)?;
    if definition.kind == ClassKind::Enum {
        let Some(case) = definition.constants.iter().find(|case| case.is_case) else { return Ok(None) };
        return Ok(Some(serde_json::json!({"name": case.name})));
    }
    if kind != Kind::Object || !active.insert(class.clone()) {
        return Ok(None);
    }
    let mut fields = serde_json::Map::new();
    for property in project.properties(class)?.into_iter().filter(|property| property.is_public) {
        if !takes_null && !has_element(types, &property)? {
            return Ok(None);
        }
        let value = match property.default {
            Some(default) if types.is_unknown_constant(&default, class) => continue,
            Some(default) => project.evaluate(&default, class)?,
            None => match argument_value(project, types, &property.name, property.hint.as_ref(), takes_null, active)? {
                Some(value) => value,
                None => return Ok(None),
            },
        };
        fields.insert(property.name, value);
    }
    active.remove(class);
    Ok(Some(fields.into()))
}

fn is_float(hint: Option<&Hint>) -> bool {
    match hint {
        Some(Hint::Nullable(inner)) => is_float(Some(inner)),
        Some(Hint::Name(kind)) => kind == "float",
        _ => false,
    }
}

pub(super) fn arguments_of(types: &Types, class: &str, options: &ModelOptions, engine: Engine) -> Result<Arguments> {
    let project = types.project;
    let handler = project.workflow(class)?.handler;
    let method = project.start_method(class)?.ok_or_else(|| Error::Project(format!("The method {class}::{handler}() does not exist.")))?;
    if is_dynamic_start(&method) {
        return Ok(options.arguments.clone());
    }
    if !options.arguments_omitted || !matches!(&options.arguments, Arguments::List(values) if values.is_empty()) {
        let count = method.parameters.len();
        for (tuple, values) in options.arguments.tuples() {
            if let Some(extra) = values.get(count).filter(|_| !method.parameters.iter().any(|parameter| parameter.variadic)) {
                let source = tuple.map_or("The option \"arguments\"".to_string(), |name| format!("The tuple {name} of the option \"arguments\""));
                let noun = if count == 1 { "parameter" } else { "parameters" };
                return Err(Error::Project(format!(
                    "{source} has {} values, but the workflow method {class}::{handler}() has {count} {noun}. Remove the extra values. The first extra value is {extra} at position {}.",
                    values.len(),
                    count + 1
                )));
            }
        }
        return Ok(options.arguments.clone());
    }
    let mut values = vec![];
    let is_audit = engine == Engine::Model && options.alternatives == Some(Alternatives::Types);
    for parameter in method.parameters.iter().take_while(|parameter| !parameter.variadic) {
        let given = argument_value(project, types, &parameter.name, parameter.hint.as_ref(), engine == Engine::Run, &mut HashSet::new())?;
        if is_audit && given.is_none() {
            break;
        }
        let value = match &parameter.default {
            Some(default) => match &default.node {
                Node::New { .. } => break,
                Node::ClassConstant { class: owner, name }
                    if engine == Engine::Run
                        && project
                            .find(owner)?
                            .is_some_and(|class| class.kind == ClassKind::Enum && class.constants.iter().any(|case| case.is_case && case.name == *name)) =>
                {
                    serde_json::json!({"name": name})
                }
                _ => match project.evaluate(default, class)? {
                    Value::Number(number) if engine == Engine::Run && is_float(parameter.hint.as_ref()) => {
                        number.as_f64().map_or(Value::Number(number), Value::from)
                    }
                    value => value,
                },
            },
            None => match given {
                Some(value) => value,
                None => break,
            },
        };
        values.push(value);
    }
    if is_audit {
        return start_variants(class, &method, types, values, options.breadth);
    }
    Ok(Arguments::List(values))
}
