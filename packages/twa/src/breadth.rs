use crate::error::Result;
use crate::project::Project;
use crate::types::{Kind, Type, Types};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Breadth {
    Small,
    #[default]
    Wide,
    Pairs,
}

impl Breadth {
    pub fn is_wide(self) -> bool {
        self != Self::Small
    }

    pub fn integers(self) -> Vec<Value> {
        if self == Self::Pairs { vec![1.into(), 2.into()] } else { vec![0.into(), 1.into()] }
    }

    pub fn list(self, project: &Project, element: &Type, first: Value) -> Result<Value> {
        if self != Self::Pairs {
            return Ok(json!([first]));
        }
        let second = other(project, element, &first)?;

        Ok(json!([first, second]))
    }
}

fn other(project: &Project, kind: &Type, value: &Value) -> Result<Value> {
    Ok(match (value, kind.kind, kind.class.as_deref()) {
        (_, Kind::Enum, Some(enumeration)) => project.cases(enumeration)?.pop().unwrap_or_else(|| value.clone()),
        (Value::Number(number), ..) => number.as_i64().map_or_else(|| value.clone(), |number| (number + 1).into()),
        (Value::String(text), ..) => format!("{text}2").into(),
        (Value::Bool(flag), ..) => (!flag).into(),
        (Value::Object(_), _, Some(class)) if project.is_own(class) => other_object(project, class, value)?,
        (Value::Object(fields), Kind::Array, _) => {
            let changed = fields.iter().map(|(key, field)| Ok((key.clone(), other(project, &kind.key(key).unwrap_or(Kind::Mixed.into()), field)?)));
            changed.collect::<Result<serde_json::Map<_, _>>>()?.into()
        }
        _ => value.clone(),
    })
}

fn other_object(project: &Project, class: &str, value: &Value) -> Result<Value> {
    let options = crate::ModelOptions::default();
    let types = Types::new(project, &options);
    let mut changed = value.clone();
    for property in project.properties(class)?.into_iter().filter(|property| property.is_public) {
        if let Some(field) = changed.get_mut(&property.name) {
            let kind = types.declared(property.hint.as_ref())?;
            if kind.is(&[Kind::Int, Kind::String, Kind::Object]) {
                *field = other(project, &kind, field)?;
            }
        }
    }

    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn second_object_of_a_list_has_other_values_in_its_properties() {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let first = json!({ "account": "account", "amount": 1, "note": null });
        let list = Breadth::Pairs.list(&project, &Type::of_class(Kind::Object, "App\\Dto\\Revision"), first.clone()).unwrap();

        assert_eq!(list, json!([first, { "account": "account2", "amount": 2, "note": null }]));
    }

    #[test]
    fn second_array_with_named_keys_has_other_values() {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let first = json!({ "name": "name", "units": 1 });
        let kind = Type::shape(vec![("name".into(), Kind::String.into()), ("units".into(), Kind::Int.into())]);

        assert_eq!(Breadth::Pairs.list(&project, &kind, first.clone()).unwrap(), json!([first, { "name": "name2", "units": 2 }]));
    }
}
