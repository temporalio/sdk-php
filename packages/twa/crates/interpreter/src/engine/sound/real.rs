use crate::engine::frame::{Frame, Held};
use crate::value::{Array, Cell, Slot, Value};
use std::rc::Rc;

pub const DEPTH: usize = 8;
pub const TEXT: usize = 3;

#[derive(Clone)]
pub enum Real {
    Absent,
    Value(Value),
    Cell(Cell),
}

impl Real {
    pub fn of_register(held: &Held) -> Option<Self> {
        match held {
            Held::Value(value) => Some(Self::Value(value.clone())),
            Held::Cell(cell) => Some(Self::Cell(cell.clone())),
            Held::Empty | Held::Call(_) | Held::Iterator(_) => None,
        }
    }

    pub fn of_slot(frame: &Frame, slot: usize) -> Self {
        frame.find(slot).map_or(Self::Absent, Self::Cell)
    }

    pub fn of_item(slot: Option<&Slot>) -> Self {
        match slot {
            None => Self::Absent,
            Some(Slot::Value(value)) => Self::Value(value.clone()),
            Some(Slot::Reference(cell)) => Self::Cell(cell.clone()),
        }
    }

    pub fn plain(self) -> Self {
        match self {
            Self::Cell(cell) => Self::Value(cell.borrow().clone()),
            other => other,
        }
    }

    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Absent, Self::Absent) => true,
            (Self::Cell(own), Self::Cell(other)) => Rc::ptr_eq(own, other),
            (Self::Value(own), Self::Value(other)) => is_same(own, other, DEPTH),
            (Self::Cell(cell), Self::Value(value)) | (Self::Value(value), Self::Cell(cell)) => is_same(&cell.borrow(), value, DEPTH),
            _ => false,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Absent => "absent".into(),
            Self::Value(value) => text(value, TEXT),
            Self::Cell(cell) => format!("&{}", cell.try_borrow().map_or_else(|_| "?".into(), |value| text(&value, TEXT))),
        }
    }
}

fn is_same(own: &Value, other: &Value, depth: usize) -> bool {
    match (own, other) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(own), Value::Bool(other)) => own == other,
        (Value::Int(own), Value::Int(other)) => own == other,
        (Value::Float(own), Value::Float(other)) => own.to_bits() == other.to_bits() || own.is_nan() && other.is_nan(),
        (Value::Text(own), Value::Text(other)) => own == other,
        (Value::Object(own), Value::Object(other)) => Rc::ptr_eq(own, other),
        (Value::Array(own), Value::Array(other)) => depth == 0 || Rc::ptr_eq(own, other) || are_same(own, other, depth - 1),
        (Value::Unknown(_), _) | (_, Value::Unknown(_)) => true,
        _ => false,
    }
}

fn are_same(own: &Array, other: &Array, depth: usize) -> bool {
    own.items.len() == other.items.len()
        && own.items.iter().zip(&other.items).all(|((key, slot), (other_key, other))| key == other_key && is_same(&slot.value(), &other.value(), depth))
}

pub fn text(value: &Value, depth: usize) -> String {
    match value {
        Value::Array(_) if depth == 0 => "[..]".into(),
        Value::Text(text) => format!("{:?}", String::from_utf8_lossy(text)),
        Value::Array(array) => {
            let items: Vec<_> =
                array.items.iter().take(8).map(|(key, slot)| format!("{}: {}", text(&key.value(), 1), text(&slot.value(), depth - 1))).collect();

            format!("[{}]", items.join(", "))
        }
        Value::Object(object) => format!("{object:?}"),
        other => format!("{other:?}"),
    }
}
