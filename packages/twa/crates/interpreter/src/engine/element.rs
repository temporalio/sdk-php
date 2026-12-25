use super::convert::{has_exact_integer, integer_of, truth_of};
use super::object::title;
use super::{Engine, Outcome};
use crate::number::{exact_text, numeric};
use crate::value::{Array, Bytes, Key, Object, Value};
use twa_php::language::Mode;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Access,
    Guard,
    Unset,
}

impl Engine<'_> {
    pub fn key(&mut self, value: &Value, purpose: Use) -> Outcome<Key> {
        Ok(match value {
            Value::Int(number) => Key::Int(*number),
            Value::Text(text) => Key::text(text),
            Value::Null => Key::Text(b""[..].into()),
            Value::Bool(value) => Key::Int(i64::from(*value)),
            Value::Float(number) => {
                if !has_exact_integer(*number) {
                    self.deprecate(format!("Implicit conversion from float {} to int loses precision", exact_text(*number)))?;
                }

                Key::Int(integer_of(*number))
            }
            Value::Unknown(unknown) => return Err(self.unknown_value(unknown)),
            Value::Array(_) | Value::Object(_) => {
                let name = value.type_name();

                return Err(self.type_error(match purpose {
                    Use::Access => format!("Cannot access offset of type {name} on array"),
                    Use::Guard => format!("Cannot access offset of type {name} in isset or empty"),
                    Use::Unset => format!("Cannot unset offset of type {name} on array"),
                }));
            }
        })
    }

    pub fn element(&mut self, container: &Value, index: &Value, mode: Mode) -> Outcome<Value> {
        let is_guard = matches!(mode, Mode::IsSet | Mode::IsEmpty);
        match container {
            Value::Unknown(_) => Ok(container.clone()),
            Value::Array(array) => {
                let key = self.key(index, if is_guard { Use::Guard } else { Use::Access })?;
                if let Some(value) = array.get(&key) {
                    return Ok(value);
                }
                if matches!(mode, Mode::Value | Mode::Update | Mode::Step | Mode::List) {
                    self.warn(match key {
                        Key::Int(number) => format!("Undefined array key {number}"),
                        Key::Text(text) => format!("Undefined array key \"{}\"", String::from_utf8_lossy(&text)),
                    })?;
                }

                Ok(Value::Null)
            }
            Value::Text(text) => match mode {
                Mode::List => Ok(Value::Null),
                Mode::Update | Mode::Step => Err(self.unknown("ArrayAccess", "a change of a part of a text")),
                Mode::Value | Mode::Property => self.character(text, index),
                Mode::Quiet | Mode::IsSet | Mode::IsEmpty | Mode::Exists | Mode::Raw => {
                    let found = guarded_offset(index).and_then(|offset| at(text, offset));

                    Ok(found.map_or(Value::Null, |byte| Value::Text([byte][..].into())))
                }
            },
            Value::Object(object) => self.offset_get(object, Some(index), mode),
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) => {
                match mode {
                    Mode::Value | Mode::Property => self.warn(format!("Trying to access array offset on {}", container.value_name()))?,
                    Mode::Update | Mode::Step => match container {
                        Value::Null | Value::Bool(false) => return self.element(&Array::default().into(), index, mode),
                        _ => return Err(self.error("Cannot use a scalar value as an array")),
                    },
                    Mode::Quiet | Mode::List | Mode::IsSet | Mode::IsEmpty | Mode::Exists | Mode::Raw => {}
                }

                Ok(Value::Null)
            }
        }
    }

    pub fn string_offset(&mut self, index: &Value) -> Outcome<i64> {
        match index {
            Value::Int(number) => Ok(*number),
            Value::Text(text) => match numeric(text) {
                Some((Value::Int(number), false)) if !text.is_empty() => Ok(number),
                Some((Value::Int(number), true)) => {
                    self.warn(format!("Illegal string offset \"{}\"", String::from_utf8_lossy(text)))?;

                    Ok(number)
                }
                _ => Err(self.type_error("Cannot access offset of type string on string")),
            },
            Value::Null | Value::Bool(_) | Value::Float(_) => {
                self.warn("String offset cast occurred")?;

                self.integer(index)
            }
            Value::Unknown(unknown) => Err(self.unknown_value(unknown)),
            Value::Array(_) | Value::Object(_) => {
                let name = index.type_name();

                Err(self.type_error(format!("Cannot access offset of type {name} on string")))
            }
        }
    }

    fn character(&mut self, text: &Bytes, index: &Value) -> Outcome<Value> {
        let offset = self.string_offset(index)?;
        let Some(byte) = at(text, offset) else {
            self.warn(format!("Uninitialized string offset {offset}"))?;

            return Ok("".into());
        };

        Ok(Value::Text([byte][..].into()))
    }

    pub fn offset_get(&mut self, object: &Object, index: Option<&Value>, mode: Mode) -> Outcome<Value> {
        self.require_array_access(object)?;
        let index = index.cloned().unwrap_or(Value::Null);
        if matches!(mode, Mode::Quiet | Mode::IsSet | Mode::IsEmpty) {
            let exists = self.call_method(object, "offsetexists", vec![index.clone()])?;
            if !self.truth(&exists)? {
                return Ok(Value::Null);
            }
            if mode == Mode::IsSet {
                return Ok(Value::Bool(true));
            }
        }

        self.call_method(object, "offsetget", vec![index])
    }

    pub fn require_array_access(&mut self, object: &Object) -> Outcome<()> {
        if object.class.is_named("ArrayAccess") {
            return Ok(());
        }

        Err(self.error(format!("Cannot use object of type {} as array", title(&object.class.name))))
    }

    pub fn judged(&self, value: Value, mode: Mode) -> Value {
        match (mode, &value) {
            (_, Value::Unknown(_)) => value,
            (Mode::IsSet, _) => Value::Bool(!value.is_null()),
            (Mode::IsEmpty, _) => Value::Bool(!truth_of(&value)),
            _ => value,
        }
    }
}

pub fn at(text: &[u8], offset: i64) -> Option<u8> {
    let position = if offset < 0 { offset + text.len() as i64 } else { offset };

    usize::try_from(position).ok().and_then(|position| text.get(position)).copied()
}

fn guarded_offset(index: &Value) -> Option<i64> {
    match index {
        Value::Int(number) => Some(*number),
        Value::Null => Some(0),
        Value::Bool(value) => Some(i64::from(*value)),
        Value::Float(number) => Some(integer_of(*number)),
        Value::Text(text) => match Key::text(text) {
            Key::Int(number) => Some(number),
            Key::Text(_) => match numeric(text) {
                Some((Value::Int(number), false)) => Some(number),
                _ => None,
            },
        },
        _ => None,
    }
}
