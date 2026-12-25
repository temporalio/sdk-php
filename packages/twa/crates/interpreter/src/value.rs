use crate::engine::object::Instance;
use indexmap::IndexMap;
use std::cell::RefCell;
use std::rc::Rc;
pub use twa_ir::graph::Name;

pub type Bytes = Rc<[u8]>;
pub type Cell = Rc<RefCell<Value>>;
pub type Object = Rc<Instance>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Int(i64),
    Text(Bytes),
}

#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(Bytes),
    Array(Rc<Array>),
    Object(Object),
    Unknown(Rc<Unknown>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    pub line: u32,
    pub kind: String,
    pub reason: String,
}

#[derive(Debug)]
pub enum Slot {
    Value(Value),
    Reference(Cell),
}

#[derive(Clone, Debug, Default)]
pub struct Array {
    pub items: IndexMap<Key, Slot>,
    pub next: Option<i64>,
    pub is_full: bool,
    pub position: usize,
}

impl Clone for Slot {
    fn clone(&self) -> Self {
        match self {
            Self::Reference(cell) if Rc::strong_count(cell) > 1 => Self::Reference(cell.clone()),
            Self::Reference(cell) => Self::Value(cell.borrow().clone()),
            Self::Value(value) => Self::Value(value.clone()),
        }
    }
}

impl Slot {
    pub fn value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Reference(cell) => cell.borrow().clone(),
        }
    }

    pub fn set(&mut self, value: Value) -> Value {
        match self {
            Self::Value(old) => std::mem::replace(old, value),
            Self::Reference(cell) => cell.replace(value),
        }
    }

    pub fn is_reference(&self) -> bool {
        matches!(self, Self::Reference(cell) if Rc::strong_count(cell) > 1)
    }

    pub fn refer(&mut self) -> Cell {
        match self {
            Self::Reference(cell) => cell.clone(),
            Self::Value(value) => {
                let cell = cell(std::mem::replace(value, Value::Null));
                *self = Self::Reference(cell.clone());

                cell
            }
        }
    }
}

pub fn cell(value: Value) -> Cell {
    Rc::new(RefCell::new(value))
}

impl Key {
    pub fn text(text: &[u8]) -> Self {
        decimal(text).map_or_else(|| Self::Text(text.into()), Self::Int)
    }

    pub fn value(&self) -> Value {
        match self {
            Self::Int(number) => Value::Int(*number),
            Self::Text(text) => Value::Text(text.clone()),
        }
    }

    pub fn bytes(&self) -> Bytes {
        match self {
            Self::Int(number) => number.to_string().into_bytes().into(),
            Self::Text(text) => text.clone(),
        }
    }
}

fn decimal(text: &[u8]) -> Option<i64> {
    let digits = text.strip_prefix(b"-").unwrap_or(text);
    let is_plain = matches!(digits, [b'1'..=b'9', ..]) || text == b"0";
    if !is_plain || digits.len() > 19 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }

    std::str::from_utf8(text).ok()?.parse().ok()
}

impl Array {
    pub fn get(&self, key: &Key) -> Option<Value> {
        self.items.get(key).map(Slot::value)
    }

    pub fn insert(&mut self, key: Key, slot: Slot) {
        if let Key::Int(number) = key {
            let next = self.next.unwrap_or(i64::MIN);
            if number >= next || self.next.is_none() {
                self.next = Some(number.saturating_add(1));
                self.is_full |= number == i64::MAX;
            }
        }
        self.items.insert(key, slot);
    }

    pub fn has_shared_array(&self) -> bool {
        self.items.values().any(|slot| slot.is_reference() && matches!(slot.value(), Value::Array(_)))
    }

    pub fn push(&mut self, slot: Slot) -> bool {
        if self.is_full {
            return false;
        }
        self.insert(Key::Int(self.next.unwrap_or(0)), slot);

        true
    }

    pub fn remove(&mut self, key: &Key) -> Option<Slot> {
        let (index, _, slot) = self.items.shift_remove_full(key)?;
        if index < self.position {
            self.position -= 1;
        }

        Some(slot)
    }
}

impl FromIterator<Value> for Array {
    fn from_iter<T: IntoIterator<Item = Value>>(values: T) -> Self {
        let mut array = Self::default();
        for value in values {
            array.push(Slot::Value(value));
        }

        array
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.as_bytes().into())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text.into_bytes().into())
    }
}

impl From<Array> for Value {
    fn from(array: Array) -> Self {
        Self::Array(Rc::new(array))
    }
}

impl Value {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Text(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
            Self::Unknown(_) => "unknown",
        }
    }

    pub fn type_name(&self) -> Name {
        match self {
            Self::Object(object) => object.class.name.split('\0').next().unwrap_or_default().into(),
            _ => self.kind().into(),
        }
    }

    pub fn value_name(&self) -> Name {
        match self {
            Self::Bool(true) => "true".into(),
            Self::Bool(false) => "false".into(),
            _ => self.type_name(),
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
}
