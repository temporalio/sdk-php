use super::real::{DEPTH, Real};
use crate::engine::object::{Field, Object, Property};
use crate::value::{Cell, Key, Slot, Value};
use std::rc::Rc;
use twa_php::declaration::Visibility;

#[derive(Clone, Debug, PartialEq)]
pub enum Print {
    Absent,
    Null,
    Bool(bool),
    Int(i64),
    Float(u64),
    Text(Rc<[u8]>),
    Object(usize),
    Cell(usize, Box<Print>),
    Array(Vec<(Key, Print)>),
    Unknown,
}

impl Print {
    fn deep(value: &Value, depth: usize) -> Self {
        match value {
            Value::Array(_) if depth == 0 => Self::Unknown,
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Bool(*value),
            Value::Int(value) => Self::Int(*value),
            Value::Float(value) => Self::Float(value.to_bits()),
            Value::Text(text) => Self::Text(text.clone()),
            Value::Object(object) => Self::Object(Rc::as_ptr(object) as usize),
            Value::Array(array) => Self::Array(array.items.iter().map(|(key, slot)| (key.clone(), Self::of_slot(slot, depth - 1))).collect()),
            Value::Unknown(_) => Self::Unknown,
        }
    }

    fn of_slot(slot: &Slot, depth: usize) -> Self {
        match slot {
            Slot::Value(value) => Self::deep(value, depth),
            Slot::Reference(cell) => Self::Cell(Rc::as_ptr(cell) as usize, Self::of_cell(cell, depth.saturating_sub(1)).into()),
        }
    }

    pub fn of_cell(cell: &Cell, depth: usize) -> Self {
        cell.try_borrow().map_or(Self::Unknown, |value| if depth == 0 { Self::Unknown } else { Self::deep(&value, depth) })
    }

    pub fn has_same_places(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Cell(own, _), Self::Cell(other, _)) => own == other,
            (Self::Array(own), Self::Array(other)) => {
                own.len() == other.len() && own.iter().zip(other).all(|((key, item), (other_key, other))| key == other_key && item.has_same_places(other))
            }
            _ => self == other,
        }
    }

    fn of_field(field: &Field) -> Self {
        match field {
            Field::Set(slot) => Self::of_slot(slot, DEPTH),
            Field::Uninitialized | Field::Unset => Self::Absent,
        }
    }

    pub fn is_known(&self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Array(items) => items.iter().all(|(_, item)| item.is_known()),
            Self::Cell(_, item) => item.is_known(),
            _ => true,
        }
    }
}

pub fn fields(object: &Object) -> Vec<(Key, Print)> {
    let own = object.fields.borrow();
    let declared = object.class.properties.iter().map(|(name, position)| (Key::Text(name.as_bytes().into()), Print::of_field(&own[*position])));
    let extra = object.extra.borrow();

    declared.chain(extra.items.iter().map(|(key, slot)| (Key::Text(key.bytes()), Print::of_slot(slot, DEPTH)))).collect()
}

pub fn field(object: &Object, name: &[u8]) -> Option<Real> {
    let name = String::from_utf8_lossy(name);
    if object.class.slots.iter().filter(|property| *property.name == *name).count() > 1 {
        return None;
    }
    let is_hidden = |property: &&std::rc::Rc<Property>| property.owner != object.class.name && property.flags.visibility == Visibility::Private;
    if object.class.slots.iter().filter(|property| *property.name == *name).any(|property| is_hidden(&property)) {
        return None;
    }
    if let Some(position) = object.class.properties.get(&*name) {
        return Some(match object.fields.borrow().get(*position)? {
            Field::Set(slot) => Real::of_item(Some(slot)),
            Field::Uninitialized | Field::Unset => Real::Absent,
        });
    }

    Some(Real::of_item(object.extra.borrow().items.get(&Key::text(name.as_bytes())).or(None::<&Slot>)))
}
