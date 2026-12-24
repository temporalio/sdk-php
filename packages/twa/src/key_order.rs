use crate::ast::Argument;
use crate::types::{Kind, Type};

pub fn operator(name: &str) -> Option<&'static str> {
    match name {
        "ksort" => Some("KeySorted"),
        "krsort" => Some("KeyReversed"),
        _ => None,
    }
}

pub fn is_exact(name: &str, arguments: &[Argument], array: &Type) -> bool {
    operator(name).is_some()
        && arguments.len() == 1
        && array.kind == Kind::Array
        && !array.nullable
        && array.keys.as_ref().is_none_or(|keys| has_one_order(keys))
}

fn has_one_order(keys: &[(String, Type)]) -> bool {
    let is_integer = |key: &String| key.parse::<i64>().is_ok();
    let is_plain = |key: &String| key.is_ascii() && !key.starts_with(|symbol: char| symbol.is_ascii_digit() || "+-. \t\n\r\x0b\x0c".contains(symbol));

    keys.iter().all(|(key, _)| is_integer(key)) || keys.iter().all(|(key, _)| is_plain(key))
}
