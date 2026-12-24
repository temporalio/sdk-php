use crate::ast::{Hint, Property};
use crate::breadth::Breadth;
use crate::error::Result;
use crate::model::{argument_value, default_value, largest_cases, object_default};
use crate::types::{DOCUMENTED_LISTS, Kind, Type, Types};
use serde_json::{Value, json};
use std::collections::HashSet;

const MOST_COMBINATIONS: usize = 8;

type Choice = (String, Vec<Value>);

pub fn object_values(types: &Types, class: &str, base: Value, read: &[String], breadth: Breadth) -> Result<Vec<Value>> {
    let choices = choices(types, class, &base, read, breadth)?;

    Ok(if combinations(&choices) > MOST_COMBINATIONS { one_change(base, &choices) } else { all_combinations(base, &choices) })
}

pub fn few_object_values(types: &Types, class: &str, base: Value, read: &[String]) -> Result<Vec<Value>> {
    let choices = choices(types, class, &base, read, Breadth::Small)?;
    let rows = choices.iter().map(|(_, others)| others.len()).max().unwrap_or_default();
    let row = |index: usize| choices.iter().fold(base.clone(), |row, (name, others)| with(&row, name, &others[index % others.len()]));

    Ok([vec![base.clone()], (0..rows).map(row).collect()].concat())
}

pub fn missing_values(types: &Types, class: &str, breadth: Breadth) -> Result<Vec<String>> {
    let Some(base) = object_default(types.project, class, false)? else { return Ok(vec![]) };
    let read = types.reads.vary(types.project, class)?;
    let choices = choices(types, class, &base, &read, breadth)?;
    let mut is_open = false;
    for property in types.project.properties(class)?.iter().filter(|property| read.contains(&property.name)) {
        is_open |= types.declared(property.hint.as_ref())?.is(&[Kind::Int, Kind::String, Kind::Array, Kind::Object, Kind::Opaque]);
    }
    let is_combined = combinations(&choices) > if breadth.is_wide() { MOST_COMBINATIONS } else { 2 };
    let texts = [(is_open, "other values of the properties of"), (is_combined, "each combination of the properties of")];

    Ok(texts.into_iter().filter(|(applies, _)| *applies).map(|(_, text)| format!("{text} {class}")).collect())
}

fn combinations(choices: &[Choice]) -> usize {
    choices.iter().map(|(_, others)| others.len() + 1).product()
}

pub fn has_element(types: &Types, property: &Property) -> Result<bool> {
    let is_array = types.declared(property.hint.as_ref())?.kind == Kind::Array;

    Ok(!is_array || list_value(types, &property.name, property.doc.as_ref(), Breadth::Small)?.is_some())
}

fn choices(types: &Types, class: &str, base: &Value, read: &[String], breadth: Breadth) -> Result<Vec<Choice>> {
    let properties = types.project.properties(class)?.into_iter().filter(|property| property.is_public && read.contains(&property.name));
    let mut choices = vec![];
    for property in properties {
        let mut values = property_values(types, &property, breadth)?;
        values.retain(|value| *value != base[&property.name]);
        if !values.is_empty() && base.get(&property.name).is_some() {
            choices.push((property.name, values));
        }
    }

    Ok(choices)
}

fn property_values(types: &Types, property: &Property, breadth: Breadth) -> Result<Vec<Value>> {
    let kind = types.declared(property.hint.as_ref())?;
    let mut values = match (kind.kind, kind.class.as_deref()) {
        (Kind::Bool, None) => vec![true.into(), false.into()],
        (Kind::Int, _) => breadth.integers(),
        (Kind::Enum, Some(class)) => largest_cases(types.project.cases(class)?).iter().map(case_name).collect(),
        (Kind::Array, _) => [vec![Value::Array(vec![])], list_value(types, &property.name, property.doc.as_ref(), breadth)?.into_iter().collect()].concat(),
        (Kind::Object, Some(class)) => {
            argument_value(types.project, types, &property.name, Some(&Hint::Name(class.into())), false, &mut HashSet::new())?.into_iter().collect()
        }
        (kind, _) => default_value(&property.name, kind).into_iter().collect(),
    };
    if kind.nullable {
        values.push(Value::Null);
    }

    Ok(values)
}

fn case_name(case: &Value) -> Value {
    json!({ "name": case["name"] })
}

pub fn list_value(types: &Types, name: &str, doc: Option<&Hint>, breadth: Breadth) -> Result<Option<Value>> {
    let hint = match doc {
        Some(Hint::Nullable(inner)) => return list_value(types, name, Some(inner), breadth),
        Some(Hint::Generic(list, arguments)) if DOCUMENTED_LISTS.contains(&list.as_str()) => arguments.last(),
        None | Some(Hint::Name(_)) => None,
        _ => return Ok(None),
    };
    let (kind, first) = match hint {
        Some(hint) => (types.declared(Some(hint))?, element_value(types, name, hint, breadth)?),
        None => (Kind::Int.into(), Some(1.into())),
    };

    first.map(|first| breadth.list(types.project, &kind, first)).transpose()
}

fn element_value(types: &Types, name: &str, hint: &Hint, breadth: Breadth) -> Result<Option<Value>> {
    if matches!(hint, Hint::Generic(..)) {
        return list_value(types, name, Some(hint), breadth);
    }
    if let Hint::Shape(fields) = hint {
        let values = fields.iter().map(|(key, field)| Ok(element_value(types, key, field, breadth)?.map(|value| (key.clone(), value))));
        return Ok(values.collect::<Result<Option<serde_json::Map<_, _>>>>()?.map(Value::Object));
    }
    let Type { kind, class, .. } = types.declared(Some(hint))?;

    Ok(match kind {
        Kind::Mixed if class.is_none() && matches!(hint, Hint::Name(_)) => Some(1.into()),
        Kind::Array => Some(Value::Array(vec![])),
        kind => default_value(name, kind),
    })
}

fn one_change(base: Value, choices: &[Choice]) -> Vec<Value> {
    let changed = choices.iter().flat_map(|(name, others)| others.iter().map(|value| with(&base, name, value))).collect::<Vec<_>>();

    [vec![base], changed].concat()
}

fn all_combinations(base: Value, choices: &[Choice]) -> Vec<Value> {
    choices.iter().fold(vec![base], |values, (name, others)| {
        let changed = others.iter().flat_map(|other| values.iter().map(|value| with(value, name, other)).collect::<Vec<_>>()).collect::<Vec<_>>();

        [values, changed].concat()
    })
}

fn with(object: &Value, name: &str, value: &Value) -> Value {
    let mut changed = object.clone();
    changed[name] = value.clone();

    changed
}
