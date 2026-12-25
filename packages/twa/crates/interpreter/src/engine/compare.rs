use super::convert::truth_of;
use super::object::{Field, title};
use super::{Engine, Outcome};
use crate::number::{echo_text, numeric};
use crate::value::{Array, Object, Slot, Value};
use std::cmp::Ordering;
use std::rc::Rc;

const NOT_COMPARABLE: i64 = 1;
const DEPTH_LIMIT: usize = 256;

fn number(ordering: Ordering) -> i64 {
    ordering as i64
}

fn is_overflow(text: &[u8]) -> bool {
    let is_whole = !text.iter().any(|byte| matches!(byte, b'.' | b'e' | b'E'));

    is_whole && matches!(numeric(text), Some((Value::Float(_), false)))
}

fn floats(left: f64, right: f64) -> i64 {
    left.partial_cmp(&right).map_or(NOT_COMPARABLE, number)
}

fn texts(left: &[u8], right: &[u8]) -> i64 {
    match (numeric(left), numeric(right)) {
        (Some((left, false)), Some((right, false))) => match (left, right) {
            (Value::Int(left), Value::Int(right)) => number(left.cmp(&right)),
            (left, right) => floats(plain_float(&left), plain_float(&right)),
        },
        _ => number(left.cmp(right)),
    }
}

fn plain_float(value: &Value) -> f64 {
    match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        _ => 0.0,
    }
}

fn with_text(value: &Value, text: &[u8]) -> i64 {
    match (value, numeric(text)) {
        (Value::Int(left), Some((Value::Int(right), false))) => number(left.cmp(&right)),
        (value, Some((right, false))) => floats(plain_float(value), plain_float(&right)),
        (Value::Int(left), _) => number(left.to_string().as_bytes().cmp(text)),
        (value, _) => {
            let left = plain_float(value);
            if left.is_nan() { NOT_COMPARABLE } else { number(echo_text(left).as_bytes().cmp(text)) }
        }
    }
}

impl Engine<'_> {
    pub fn is_identical(&mut self, left: &Value, right: &Value) -> Outcome<bool> {
        Ok(match (left, right) {
            (Value::Unknown(unknown), _) | (_, Value::Unknown(unknown)) => return Err(self.unknown_value(unknown)),
            (Value::Null, Value::Null) => true,
            (Value::Bool(left), Value::Bool(right)) => left == right,
            (Value::Int(left), Value::Int(right)) => left == right,
            (Value::Float(left), Value::Float(right)) => left == right,
            (Value::Text(left), Value::Text(right)) => left == right,
            (Value::Object(left), Value::Object(right)) => Rc::ptr_eq(left, right),
            (Value::Array(left), Value::Array(right)) => {
                if Rc::ptr_eq(left, right) {
                    return Ok(true);
                }
                if left.has_shared_array() || right.has_shared_array() {
                    return Err(self.unknown("Binary", "a comparison of arrays with references to arrays"));
                }
                if left.items.len() != right.items.len() {
                    return Ok(false);
                }
                for ((left_key, left), (right_key, right)) in left.items.iter().zip(&right.items) {
                    if left_key != right_key || !self.is_identical(&left.value(), &right.value())? {
                        return Ok(false);
                    }
                }

                true
            }
            _ => false,
        })
    }

    pub fn is_equal(&mut self, left: &Value, right: &Value) -> Outcome<bool> {
        if let (Value::Text(left), Value::Text(right)) = (left, right)
            && left == right
        {
            return Ok(true);
        }

        self.compared(left, right, true, 0).map(|order| order == 0)
    }

    pub fn compare_values(&mut self, left: &Value, right: &Value) -> Outcome<i64> {
        self.compared(left, right, false, 0)
    }

    fn compared(&mut self, left: &Value, right: &Value, is_equality: bool, depth: usize) -> Outcome<i64> {
        if depth > DEPTH_LIMIT {
            return Err(self.unknown("Binary", "a comparison of values that contain themselves"));
        }
        Ok(match (left, right) {
            (Value::Unknown(unknown), _) | (_, Value::Unknown(unknown)) => return Err(self.unknown_value(unknown)),
            (Value::Int(left), Value::Int(right)) => number(left.cmp(right)),
            (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => floats(plain_float(left), plain_float(right)),
            (Value::Text(left), Value::Text(right)) if is_overflow(left) || is_overflow(right) => {
                return Err(self.unknown("Binary", "a comparison of texts with large numbers"));
            }
            (Value::Text(left), Value::Text(right)) => texts(left, right),
            (Value::Array(left), Value::Array(right)) => self.arrays(left, right, is_equality, depth)?,
            (Value::Object(left), Value::Object(right)) => self.objects(left, right, is_equality, depth)?,
            (Value::Object(object), _) | (_, Value::Object(object)) if self.case_name(object).is_some() => NOT_COMPARABLE,
            (Value::Null, Value::Text(text)) => -i64::from(!text.is_empty()),
            (Value::Text(text), Value::Null) => i64::from(!text.is_empty()),
            (Value::Null | Value::Bool(_), _) | (_, Value::Null | Value::Bool(_)) => number(truth_of(left).cmp(&truth_of(right))),
            (Value::Object(object), other) => self.object_with(object, other, is_equality, depth)?,
            (other, Value::Object(object)) => -self.object_with(object, other, is_equality, depth)?,
            (Value::Int(_) | Value::Float(_), Value::Text(text)) => with_text(left, text),
            (Value::Text(text), Value::Int(_) | Value::Float(_)) => match with_text(right, text) {
                NOT_COMPARABLE if matches!(right, Value::Float(right) if right.is_nan()) => NOT_COMPARABLE,
                order => -order,
            },
            (Value::Array(_), _) => 1,
            (_, Value::Array(_)) => -1,
        })
    }

    fn object_with(&mut self, object: &Object, other: &Value, is_equality: bool, depth: usize) -> Outcome<i64> {
        match other {
            Value::Text(_) if object.class.method("__tostring").is_some() => {
                let text = self.text_of(&Value::Object(object.clone()))?;

                self.compared(&Value::Text(text), other, is_equality, depth + 1)
            }
            Value::Int(_) | Value::Float(_) => {
                let kind = other.kind();
                self.note(format!("Object of class {} could not be converted to {kind}", title(&object.class.name)))?;

                self.compared(&Value::Int(1), other, is_equality, depth + 1)
            }
            _ => Ok(1),
        }
    }

    fn arrays(&mut self, left: &Rc<Array>, right: &Rc<Array>, is_equality: bool, depth: usize) -> Outcome<i64> {
        if Rc::ptr_eq(left, right) {
            return Ok(0);
        }
        if left.items.len() != right.items.len() {
            return Ok(number(left.items.len().cmp(&right.items.len())));
        }
        for (key, value) in &left.items {
            let Some(other) = right.get(key) else { return Ok(NOT_COMPARABLE) };
            let order = self.compared(&value.value(), &other, is_equality, depth + 1)?;
            if order != 0 {
                return Ok(order);
            }
        }

        Ok(0)
    }

    fn objects(&mut self, left: &Object, right: &Object, is_equality: bool, depth: usize) -> Outcome<i64> {
        if Rc::ptr_eq(left, right) {
            return Ok(0);
        }
        let is_opaque = left.class.kind() == twa_php::declaration::ClassKind::Enum || left.closure().is_some();
        if !Rc::ptr_eq(&left.class, &right.class) || is_opaque {
            return Ok(NOT_COMPARABLE);
        }
        let (fields, others) = (left.fields.borrow().clone(), right.fields.borrow().clone());
        for (field, other) in fields.iter().zip(&others) {
            match (field, other) {
                (Field::Set(field), Field::Set(other)) => {
                    let order = self.compared(&field.value(), &other.value(), is_equality, depth + 1)?;
                    if order != 0 {
                        return Ok(order);
                    }
                }
                (Field::Set(_), _) | (_, Field::Set(_)) => return Ok(NOT_COMPARABLE),
                _ => {}
            }
        }
        let extra = |object: &Object| {
            let mut array = Array::default();
            for (key, slot) in &object.extra.borrow().items {
                array.insert(key.clone(), Slot::Value(slot.value()));
            }

            Rc::new(array)
        };

        self.arrays(&extra(left), &extra(right), is_equality, depth)
    }
}
