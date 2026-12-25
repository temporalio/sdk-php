use super::number;
use twa_ir::graph::{Constant, Key};

pub fn key(constant: &Constant) -> Option<Key> {
    match constant {
        Constant::Absent => None,
        Constant::Null => Some(Key::text("")),
        Constant::Bool(value) => Some(Key::Int((*value).into())),
        Constant::Int(value) => Some(Key::Int(*value)),
        Constant::Float(_) => number::integer(constant).map(Key::Int),
        Constant::Text(text) => {
            Some(match std::str::from_utf8(text).ok().and_then(|text| text.parse::<i64>().ok().filter(|number| number.to_string() == text)) {
                Some(number) => Key::Int(number),
                None => Key::Text(text.clone()),
            })
        }
    }
}
