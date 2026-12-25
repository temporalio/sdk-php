use crate::ast::Hint;
use crate::compiler::OPAQUE;
use crate::error::Result;
use crate::types::{DOCUMENTED_LISTS, Kind, Type, Types, UNTYPED};
use crate::unknown_inputs::UNKNOWN;
use serde_json::{Value, json};

pub fn unknown_value() -> Value {
    json!({ "constant": OPAQUE })
}

pub fn is_unknown(value: &Value) -> bool {
    *value == unknown_value()
}

pub fn unknown_text(declared: &Type) -> Type {
    Type { nullable: declared.nullable, ..Type::opaque("string") }.decoded()
}

pub fn unknown_items(types: &Types, documented: Option<&Hint>) -> Result<Type> {
    let item = |hint: &Hint| -> Result<Type> {
        let declared = types.declared(Some(hint))?;
        Ok(match declared.kind {
            Kind::String => unknown_text(&declared),
            Kind::Int | Kind::Bool => declared,
            _ => Type::opaque(UNTYPED).decoded(),
        })
    };

    Ok(match documented {
        Some(Hint::Shape(fields)) => Type::shape(fields.iter().map(|(name, field)| Ok((name.clone(), item(field)?))).collect::<Result<_>>()?),
        Some(Hint::Generic(list, arguments)) if DOCUMENTED_LISTS.contains(&list.as_str()) => Type::list(arguments.last().map(item).transpose()?),
        _ => Type::list(Some(Type::opaque(UNTYPED).decoded())),
    })
}

pub fn unknown_elements(value: &Value) -> Value {
    value.as_array().map_or(Value::Null, |items| items.iter().map(|_| unknown_value()).collect())
}

fn replaced(value: &Value, change: &impl Fn(&Value) -> Option<Value>) -> Value {
    change(value).unwrap_or_else(|| match value {
        Value::Array(items) => items.iter().map(|item| replaced(item, change)).collect(),
        Value::Object(fields) => fields.iter().map(|(name, item)| (name.clone(), replaced(item, change))).collect(),
        value => value.clone(),
    })
}

pub fn without_texts(value: &Value) -> Value {
    replaced(value, &|value| value.is_string().then(unknown_value))
}

pub fn shown(value: &Value) -> Value {
    replaced(value, &|value| is_unknown(value).then(|| UNKNOWN.into()))
}

pub fn holds_unknown(value: &Value) -> bool {
    shown(value) != *value
}

pub fn hide_texts(types: &Types, class: &str, value: &mut Value) -> Result<()> {
    for property in types.project.properties(class)? {
        let Some(field) = value.get_mut(&property.name) else { continue };
        let declared = types.declared(property.hint.as_ref())?;
        match (declared.kind, property.doc) {
            (Kind::Object, _) => hide_texts(types, declared.class.as_deref().unwrap_or_default(), field)?,
            (Kind::Array, None | Some(Hint::Name(_))) => *field = unknown_elements(field),
            (Kind::Array | Kind::String, _) => *field = without_texts(field),
            _ => {}
        }
    }

    Ok(())
}
