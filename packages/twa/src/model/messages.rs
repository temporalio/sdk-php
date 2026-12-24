use super::Constants;
use super::alternatives::{alternatives, many_cases, object_default};
use super::constants::{Input, compared_constants, with_constants};
use super::start::argument_value;
use crate::ast::{Function, Node};
use crate::breadth::Breadth;
use crate::error::Result;
use crate::options::ModelOptions;
use crate::project::Project;
use crate::property_values::object_values;
use crate::types::{Environment, Kind, Type, Types, argument};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const OTHER_NAME: &str = "other";
const MAX_READ_VALUES: u64 = 16;

pub(crate) fn declared_messages(project: &Project, class: &str, options: &ModelOptions) -> Result<(ModelOptions, bool, Vec<String>, Vec<String>)> {
    let workflow = project.workflow(class)?;
    let types = Types::new(project, options);
    types.instance.replace(class.into());
    let mut world = options.clone();
    let mut combined = false;
    let mut capped = vec![];
    let mut left_out = vec![];
    let constants = compared_constants(project, class, &[])?;
    let registrations = project.registrations(class)?;
    for (kind, messages, methods) in [("signal", &mut world.signals, &workflow.signals), ("update", &mut world.updates, &workflow.updates)] {
        let mut handlers = vec![];
        for (name, handler) in methods {
            handlers.push((Some(name.clone()), project.method(class, handler)?));
        }
        for registration in registrations.iter().filter(|registration| registration.kind == kind && !registration.is_dynamic) {
            handlers.push((registration.name.clone(), registration.handler.clone()));
        }
        for (name, handler) in handlers {
            let alternatives = match &handler {
                Some(method) => parameter_alternatives(&types, method, &constants, options)?,
                None => None,
            };
            if let (Some(name), Some(alternatives), Some(method)) = (&name, alternatives, &handler) {
                combined |= alternatives.iter().filter(|values| values.len() > 1).count() > 1;
                messages.entry(name.clone()).or_insert_with(|| one_change_at_a_time(&alternatives));
                for parameter in &method.parameters {
                    if let Some(enumeration) = many_cases(project, &types.declared(parameter.hint.as_ref())?)?
                        && !capped.contains(&enumeration)
                    {
                        capped.push(enumeration);
                    }
                }
            } else {
                left_out.push(name.map_or_else(|| format!("a {kind} with a name that the code calculates"), |name| format!("the {kind} {name}")));
            }
        }
        for registration in registrations.iter().filter(|registration| registration.kind == kind && registration.is_dynamic) {
            let Some(values) = registration.handler.as_ref().map(|handler| read_values(&types, handler, options.breadth)).transpose()?.flatten() else {
                left_out.push(format!("each {kind} of the dynamic handler"));
                continue;
            };
            let compared = registration.handler.as_ref().and_then(|handler| constants.get(&Input::Argument(handler.name.clone(), 0)));
            let names = compared.into_iter().flatten().filter_map(Value::as_str).chain([OTHER_NAME]);
            for name in names {
                messages.entry(name.into()).or_insert_with(|| one_change_at_a_time(&values));
            }
        }
    }
    world.max_messages = world.max_messages.max(world.signals.len() + world.updates.len());

    Ok((world, combined, capped, left_out))
}

fn parameter_alternatives(types: &Types, method: &Function, constants: &Constants, options: &ModelOptions) -> Result<Option<Vec<Vec<Value>>>> {
    let (project, breadth) = (types.project, options.breadth);
    let mut parameters = vec![];
    for (index, parameter) in method.parameters.iter().take_while(|parameter| !parameter.variadic).enumerate() {
        let kind = types.declared(parameter.hint.as_ref())?;
        parameters.push(match kind.kind {
            Kind::Object | Kind::Mixed => match argument_value(project, types, &parameter.name, parameter.hint.as_ref(), false, &mut HashSet::new())? {
                Some(value) => message_values(types, &kind, value, breadth)?,
                None if options.known_messages => return Ok(None),
                None => break,
            },
            _ => with_constants(alternatives(project, &parameter.name, &kind, breadth)?, &kind, constants.get(&Input::Argument(method.name.clone(), index))),
        });
    }

    Ok(Some(parameters))
}

fn one_change_at_a_time(alternatives: &[Vec<Value>]) -> Vec<Vec<Value>> {
    let first: Vec<Value> = alternatives.iter().map(|values| values[0].clone()).collect();
    let mut variants = vec![first.clone()];
    for (index, values) in alternatives.iter().enumerate() {
        for value in &values[1..] {
            let mut variant = first.clone();
            variant[index] = value.clone();
            variants.push(variant);
        }
    }

    variants
}

pub(crate) fn asked_queries(rules: &Value) -> Vec<String> {
    match rules {
        Value::Array(items) => items.iter().flat_map(asked_queries).collect(),
        Value::Object(fields) => {
            let named = fields.get("query").and_then(|query| query.as_str().or_else(|| query.get("name")?.as_str()));
            named.map(String::from).into_iter().chain(fields.values().flat_map(asked_queries)).collect()
        }
        _ => vec![],
    }
}

fn read_values(types: &Types, handler: &Rc<Function>, breadth: Breadth) -> Result<Option<Vec<Vec<Value>>>> {
    let Some(values) = handler.parameters.get(1) else { return Ok(Some(vec![])) };
    let environment = Environment::new("", String::new(), handler.clone(), HashMap::new(), None);
    let mut reads = vec![];
    for statement in &handler.body {
        statement.any(&mut |node| {
            if let Node::Method { owner, name, arguments } = node
                && name == "getValue"
                && matches!(&owner.node, Node::Variable(owner) if *owner == values.name)
            {
                reads.push(arguments.clone());
            }
            false
        });
    }
    let mut kinds: Vec<Option<Type>> = vec![];
    for arguments in &reads {
        let index = argument(arguments, 0, "index").and_then(|index| types.project.evaluate(index, "").ok()?.as_u64());
        let Some(index) = index.filter(|index| *index < MAX_READ_VALUES).map(|index| index as usize) else { return Ok(None) };
        kinds.resize(kinds.len().max(index + 1), None);
        kinds[index] = Some(types.payload_type(arguments, &environment)?);
    }
    let mut found = vec![];
    for kind in kinds {
        found.push(match kind {
            Some(kind) if kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Array]) => alternatives(types.project, "value", &kind, breadth)?,
            Some(kind) if !kind.is_opaque() || kind.class.is_some() => return Ok(None),
            _ => vec![Value::Null],
        });
    }

    Ok(Some(found))
}

fn message_values(types: &Types, kind: &Type, value: Value, breadth: Breadth) -> Result<Vec<Value>> {
    let Some(class) = kind.class.as_deref().filter(|_| kind.kind == Kind::Object) else { return Ok(vec![value]) };
    let Some(base) = object_default(types.project, class, false)? else { return Ok(vec![value]) };
    let public = types.project.properties(class)?.into_iter().filter(|property| property.is_public).map(|property| property.name);
    let values = if breadth.is_wide() { object_values(types, class, base, &public.collect::<Vec<_>>(), breadth)? } else { vec![base] };

    Ok(kind.nullable.then_some(Value::Null).into_iter().chain(values).collect())
}
