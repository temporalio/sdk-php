use crate::export::{object, quoted};
use twa_ir::graph::{Constant, Key};
use twa_php::index::Index;
use twa_php::index::value::Value;

const UNKNOWN: &str = "Opaque";

pub fn text(index: &Index, value: &Value) -> String {
    match value {
        Value::Constant(constant) => scalar(constant),
        Value::Array(items) => {
            let entry = |(key, value)| format!("Entry({}, {})", self::key(key), text(index, value));

            format!("<<{}>>", items.iter().map(entry).collect::<Vec<_>>().join(", "))
        }
        Value::Object { arguments, .. } => {
            let entry =
                |(name, value): &(Option<twa_ir::graph::Name>, Value)| Some(format!("Entry({}, {})", quoted(name.as_ref()?.as_bytes()), text(index, value)));

            format!("<<{}>>", arguments.iter().filter_map(entry).collect::<Vec<_>>().join(", "))
        }
        Value::Case { class, name } => {
            let value = match index.case_field(class, name, b"value") {
                Value::Constant(value) => Some(("value", scalar(&value))),
                _ => None,
            };

            object(class, [("name", quoted(name.as_bytes()))].into_iter().chain(value))
        }
        Value::Closure(_) | Value::GlobalConstant(_) | Value::Missing(_) | Value::Unknown(_) => UNKNOWN.into(),
    }
}

fn scalar(constant: &Constant) -> String {
    match constant {
        Constant::Absent => twa_php::language::ABSENT.into(),
        Constant::Null => "Null".into(),
        Constant::Bool(value) => value.to_string().to_uppercase(),
        Constant::Int(number) if *number < 0 => format!("({number})"),
        Constant::Int(number) => number.to_string(),
        Constant::Float(_) => UNKNOWN.into(),
        Constant::Text(text) => quoted(text),
    }
}

fn key(key: &Key) -> String {
    match key {
        Key::Int(number) => scalar(&Constant::Int(*number)),
        Key::Text(text) => quoted(text),
        Key::Content => UNKNOWN.into(),
    }
}
