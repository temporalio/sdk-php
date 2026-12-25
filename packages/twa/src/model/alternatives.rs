use super::ENUM_CASES;
use super::start::argument_value;
use crate::ast::Hint;
use crate::breadth::Breadth;
use crate::error::{Action, Error, Result};
use crate::options::ModelOptions;
use crate::project::Project;
use crate::property_values::{few_object_values, object_values};
use crate::types::{Kind, Type, Types};
use crate::unknown_data::hide_texts;
use serde_json::Value;
use std::collections::HashSet;

pub(crate) fn object_default(project: &Project, class: &str) -> Result<Option<Value>> {
    let options = ModelOptions::default();
    let types = Types::new(project, &options);
    if types.named(class)?.kind != Kind::Object {
        return Ok(None);
    }

    argument_value(project, &types, class, Some(&Hint::Name(class.into())), &mut HashSet::new())
}

pub(crate) fn object_alternatives(types: &Types, class: &str, breadth: Breadth) -> Result<Vec<Value>> {
    let Some(value) = object_default(types.project, class)? else { return Ok(vec![]) };
    let read = types.reads.vary(types.project, class)?;

    let mut values = match breadth.is_wide() {
        true => object_values(types, class, value, &read, breadth)?,
        false => few_object_values(types, class, value, &read)?,
    };
    for value in values.iter_mut().filter(|_| !types.takes_defaults()) {
        hide_texts(types, class, value)?;
    }

    Ok(values)
}

pub(super) fn alternatives(project: &Project, name: &str, kind: &Type, breadth: Breadth) -> Result<Vec<Value>> {
    let mut values = match (kind.kind, kind.class.as_deref()) {
        (Kind::Enum, Some(class)) => largest_cases(project.cases(class)?),
        (Kind::Bool, Some("true")) => vec![true.into()],
        (Kind::Bool, Some("false")) => vec![false.into()],
        (Kind::Bool, _) => vec![true.into(), false.into()],
        (Kind::Int, _) => breadth.integers(),
        (Kind::Array, _) if breadth.is_wide() => vec![Value::Array(vec![]), elements(project, name, kind, breadth)?],
        (Kind::Array, _) => vec![Value::Array(vec![])],
        (Kind::Object, Some(class)) => object_default(project, class)?.into_iter().collect(),
        _ => default_value(name, kind.kind).into_iter().collect(),
    };
    if kind.nullable && !values.contains(&Value::Null) {
        values.insert(0, Value::Null);
    }
    if values.is_empty() {
        let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
        return Err(Error::Project(format!("Set the results of {name}. {}", Action::Give(&shape).text())));
    }

    Ok(values)
}

pub(super) fn many_cases(project: &Project, kind: &Type) -> Result<Option<String>> {
    match (kind.kind, kind.class.as_deref()) {
        (Kind::Enum, Some(enumeration)) if project.cases(enumeration)?.len() > ENUM_CASES => Ok(Some(enumeration.to_string())),
        _ => Ok(None),
    }
}

pub(crate) fn largest_cases(mut cases: Vec<Value>) -> Vec<Value> {
    if cases.len() > ENUM_CASES {
        cases.drain(1..cases.len() - 1);
    }

    cases
}

fn element(project: &Project, name: &str, list: &Type) -> Value {
    let declared = list.element.as_ref().and_then(|element| alternatives(project, name, element, Breadth::Small).ok());

    declared.and_then(|values| values.into_iter().find(|value| !value.is_null())).unwrap_or_else(|| 1.into())
}

pub(crate) fn default_value(name: &str, kind: Kind) -> Option<Value> {
    match kind {
        Kind::Null => Some(Value::Null),
        Kind::Bool => Some(true.into()),
        Kind::Int => Some(1.into()),
        Kind::String => Some(name.into()),
        _ => None,
    }
}

pub(super) fn elements(project: &Project, name: &str, list: &Type, breadth: Breadth) -> Result<Value> {
    breadth.list(project, &list.element_or_mixed(), element(project, name, list))
}
