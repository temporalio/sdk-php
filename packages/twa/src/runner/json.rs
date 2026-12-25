use super::Read;
use super::reader::{Item, unread};
use serde_json::{Value, json};

pub(super) fn json(item: Item, line: u32) -> Read<Value> {
    match item {
        Item::Php(value) | Item::Expression(value) => Ok(value),
        _ => Err(unread(line, "an object that is not a value or an expression")),
    }
}

pub(super) fn values_of(items: &[Item], line: u32) -> Read<Vec<Value>> {
    items.iter().map(|item| json(item.clone(), line)).collect()
}

pub(super) fn call(name: &str, arguments: Option<Vec<Value>>) -> Value {
    match arguments {
        None => name.into(),
        Some(arguments) => json!({"name": name, "arguments": arguments}),
    }
}

pub(super) fn expression_of(item: Item, line: u32) -> Read<Value> {
    match item {
        Item::Expression(node) => Ok(node),
        item => Ok(json!({"value": json(item, line)?})),
    }
}

pub(super) fn strings(items: &[Item], line: u32) -> Read<Vec<Value>> {
    items
        .iter()
        .map(|item| match item {
            Item::Php(text @ Value::String(_)) => Ok(text.clone()),
            _ => Err(unread(line, "a path item that is not a string")),
        })
        .collect()
}
