use super::object::{Field, Inner, Instance, title};
use super::{Engine, Outcome};
use crate::number::{echo_text, numeric};
use crate::value::{Array, Bytes, Key, Slot, Value};
use std::rc::Rc;

pub fn integer_of(number: f64) -> i64 {
    if !number.is_finite() {
        return 0;
    }
    if number.abs() < 9.2e18 {
        return number as i64;
    }
    let size = 2f64.powi(64);
    let rest = number.trunc() % size;

    (if rest < 0.0 { rest + size } else { rest }) as u64 as i64
}

pub fn has_exact_integer(number: f64) -> bool {
    number.is_finite() && number.fract() == 0.0 && (-(2f64.powi(63))..2f64.powi(63)).contains(&number)
}

pub fn truth_of(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Int(number) => *number != 0,
        Value::Float(number) => *number != 0.0,
        Value::Text(text) => !matches!(**text, [] | [b'0']),
        Value::Array(array) => !array.items.is_empty(),
        Value::Object(_) | Value::Unknown(_) => true,
    }
}

impl Engine<'_> {
    pub fn truth(&mut self, value: &Value) -> Outcome<bool> {
        match value {
            Value::Unknown(unknown) => Err(self.unknown_value(unknown)),
            value => Ok(truth_of(value)),
        }
    }

    pub fn text_of(&mut self, value: &Value) -> Outcome<Bytes> {
        Ok(match value {
            Value::Null | Value::Bool(false) => b""[..].into(),
            Value::Bool(true) => b"1"[..].into(),
            Value::Int(number) => number.to_string().into_bytes().into(),
            Value::Float(number) => echo_text(*number).into_bytes().into(),
            Value::Text(text) => text.clone(),
            Value::Array(_) => {
                self.warn("Array to string conversion")?;
                b"Array"[..].into()
            }
            Value::Object(object) if object.class.method("__tostring").is_some() => match self.call_method(object, "__tostring", vec![])? {
                Value::Text(text) => text,
                _ => return Err(self.unknown("MethodCall", "a conversion to text without a text")),
            },
            Value::Object(object) => {
                return Err(self.error(format!("Object of class {} could not be converted to string", title(&object.class.name))));
            }
            Value::Unknown(unknown) => return Err(self.unknown_value(unknown)),
        })
    }

    pub fn integer(&mut self, value: &Value) -> Outcome<i64> {
        Ok(match value {
            Value::Null => 0,
            Value::Bool(value) => i64::from(*value),
            Value::Int(number) => *number,
            Value::Float(number) => integer_of(*number),
            Value::Text(text) => match numeric(text) {
                Some((Value::Int(number), _)) => number,
                Some((Value::Float(number), _)) if number.is_finite() => number.max(i64::MIN as f64) as i64,
                _ => 0,
            },
            Value::Array(array) => i64::from(!array.items.is_empty()),
            Value::Object(object) => {
                self.warn(format!("Object of class {} could not be converted to int", title(&object.class.name)))?;
                1
            }
            Value::Unknown(unknown) => return Err(self.unknown_value(unknown)),
        })
    }

    pub fn float(&mut self, value: &Value) -> Outcome<f64> {
        Ok(match value {
            Value::Float(number) => *number,
            Value::Text(text) => match numeric(text) {
                Some((Value::Int(number), _)) => number as f64,
                Some((Value::Float(number), _)) => number,
                _ => 0.0,
            },
            Value::Object(object) => {
                self.warn(format!("Object of class {} could not be converted to float", title(&object.class.name)))?;
                1.0
            }
            other => self.integer(other)? as f64,
        })
    }

    pub fn cast_to_array(&mut self, value: &Value) -> Outcome<Value> {
        Ok(match value {
            Value::Null => Array::default().into(),
            Value::Array(_) => value.clone(),
            Value::Object(object) if object.closure().is_some() => Array::from_iter([value.clone()]).into(),
            Value::Object(object) => {
                let mut array = Array::default();
                for (property, field) in object.class.slots.iter().zip(object.fields.borrow().iter()) {
                    let Field::Set(slot) = field else { continue };
                    let prefix = match property.flags.visibility {
                        twa_php::declaration::Visibility::Public => String::new(),
                        twa_php::declaration::Visibility::Protected => "\0*\0".into(),
                        twa_php::declaration::Visibility::Private => format!("\0{}\0", property.owner),
                    };
                    array.insert(Key::text(format!("{prefix}{}", property.name).as_bytes()), slot.clone());
                }
                for (key, slot) in &object.extra.borrow().items {
                    array.insert(Key::text(&key.bytes()), slot.clone());
                }

                array.into()
            }
            value => Array::from_iter([value.clone()]).into(),
        })
    }

    pub fn cast_to_object(&mut self, value: &Value) -> Outcome<Value> {
        if matches!(value, Value::Object(_)) {
            return Ok(value.clone());
        }
        let class = self.known_class("stdClass")?;
        let mut extra = Array::default();
        match value {
            Value::Null | Value::Object(_) => {}
            Value::Array(array) => {
                for (key, slot) in &array.items {
                    extra.insert(key.clone(), slot.clone());
                }
            }
            value => extra.insert(Key::text(b"scalar"), Slot::Value(value.clone())),
        }
        let object = Instance::create(class, vec![], Inner::None);
        *object.extra.borrow_mut() = extra;

        Ok(Value::Object(object))
    }

    pub fn array_of(value: &Value) -> Option<&Rc<Array>> {
        match value {
            Value::Array(array) => Some(array),
            _ => None,
        }
    }
}
