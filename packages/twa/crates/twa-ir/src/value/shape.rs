use super::{Atom, Value};
use crate::graph::{Constant, Key};
use std::collections::BTreeMap;

const LIMIT: usize = 32;
const HEIGHT: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    items: BTreeMap<Key, Value>,
    rest: Option<Box<Value>>,
    next: Option<i64>,
    is_over_limit: bool,
    is_in_order: bool,
    can_be_full: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Self { items: BTreeMap::new(), rest: None, next: Some(0), is_over_limit: false, is_in_order: true, can_be_full: false }
    }
}

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.rest.is_none()
    }

    pub fn items(&self) -> impl Iterator<Item = (&Key, &Value)> {
        self.items.iter()
    }

    pub fn is_in_order(&self) -> bool {
        self.is_in_order
    }

    pub fn can_be_full(&self) -> bool {
        self.can_be_full
    }

    pub fn rest(&self) -> Option<&Value> {
        self.rest.as_deref()
    }

    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.items.values().chain(self.rest())
    }

    pub fn get(&self, key: Option<&Key>, lost: &mut Vec<Atom>) -> Value {
        if let Some(value) = key.and_then(|key| self.items.get(key)) {
            return value.clone();
        }
        let mut found = Value::constant(Constant::Absent);
        for value in self.items.values().filter(|_| key.is_none()).chain(self.rest()) {
            found.join(value, lost);
        }

        found
    }

    pub fn set(&mut self, key: Option<&Key>, value: Value, lost: &mut Vec<Atom>) {
        let value = value.unnamed().limited(HEIGHT, lost);
        self.can_be_full |= key.is_none_or(|key| *key == Key::Int(i64::MAX));
        let Some(key) = key else { return self.spread(&value, |_, _| true, lost) };
        self.is_in_order &= self.keeps_order(key);
        if let Key::Int(number) = key {
            self.next = self.next.filter(|_| *number >= 0).and_then(|next| Some(next.max(number.checked_add(1)?)));
        }
        self.items.insert(key.clone(), value);
        self.shorten(lost);
    }

    fn keeps_order(&self, key: &Key) -> bool {
        match self.items.get(key) {
            Some(old) => !old.content.has(&Constant::Absent),
            None => matches!(key, Key::Int(number) if self.next == Some(*number)),
        }
    }

    pub fn replace(&mut self, key: Option<&Key>, value: Value, lost: &mut Vec<Atom>) {
        let value = value.unnamed().limited(HEIGHT, lost);
        match key {
            Some(key) => {
                self.is_in_order &= self.keeps_order(key);
                self.items.insert(key.clone(), value);
                self.shorten(lost);
            }
            None => self.spread(&value, |_, _| true, lost),
        }
    }

    pub fn push(&mut self, value: Value, lost: &mut Vec<Atom>) {
        let value = value.unnamed().limited(HEIGHT, lost);
        match self.next {
            Some(next) if self.rest.is_none() => self.set(Some(&Key::Int(next)), value, lost),
            _ => self.spread(&value, |key, item| matches!(key, Key::Int(_)) && item.content.has(&Constant::Absent), lost),
        }
    }

    pub fn remove(&mut self, key: Option<&Key>, lost: &mut Vec<Atom>) {
        let absent = Value::constant(Constant::Absent);
        match key {
            Some(key) if self.items.contains_key(key) || self.rest.is_some() => {
                self.items.insert(key.clone(), absent);
                self.shorten(lost);
            }
            Some(_) => {}
            None => {
                for item in self.items.values_mut() {
                    item.join(&absent, lost);
                }
            }
        }
    }

    pub(crate) fn map(&self, change: &mut dyn FnMut(Option<&Key>, &Value) -> Value) -> Self {
        Self {
            items: self.items.iter().map(|(key, value)| (key.clone(), change(Some(key), value))).collect(),
            rest: self.rest().map(|rest| Box::new(change(None, rest))),
            next: self.next,
            is_over_limit: self.is_over_limit,
            is_in_order: self.is_in_order,
            can_be_full: self.can_be_full,
        }
    }

    pub(super) fn limited(&self, height: usize, lost: &mut Vec<Atom>) -> Self {
        let mut limited = |value: &Value| value.clone().limited(height, lost);

        Self {
            items: self.items.iter().map(|(key, value)| (key.clone(), limited(value))).collect(),
            rest: self.rest().map(|rest| Box::new(limited(rest))),
            next: self.next,
            is_over_limit: self.is_over_limit,
            is_in_order: self.is_in_order,
            can_be_full: self.can_be_full,
        }
    }

    fn spread(&mut self, value: &Value, is_possible: fn(&Key, &Value) -> bool, lost: &mut Vec<Atom>) {
        self.next = None;
        for (_, item) in self.items.iter_mut().filter(|(key, item)| is_possible(key, item)) {
            item.join(value, lost);
        }
        self.add_rest(value, lost);
    }

    fn add_rest(&mut self, value: &Value, lost: &mut Vec<Atom>) -> bool {
        self.rest.get_or_insert_default().join(value, lost)
    }

    fn shorten(&mut self, lost: &mut Vec<Atom>) {
        if self.items.len() > LIMIT {
            self.forget_keys(lost);
        }
    }

    fn forget_keys(&mut self, lost: &mut Vec<Atom>) {
        self.next = None;
        for value in std::mem::take(&mut self.items).into_values() {
            self.add_rest(&value, lost);
        }
    }

    fn join_values(&mut self, other: &Self, lost: &mut Vec<Atom>) -> bool {
        let mut has_changed = !self.items.is_empty() || !self.is_over_limit || !self.can_be_full && other.can_be_full;
        self.is_over_limit = true;
        self.can_be_full |= other.can_be_full;
        self.forget_keys(lost);
        for value in other.values() {
            has_changed |= self.add_rest(value, lost);
        }

        has_changed
    }

    pub(super) fn join(&mut self, other: &Self, lost: &mut Vec<Atom>) -> bool {
        if self.is_over_limit || other.is_over_limit {
            return self.join_values(other, lost);
        }
        let mut has_changed = self.next.is_some() && self.next != other.next;
        if has_changed {
            self.next = None;
        }
        has_changed |= self.is_in_order && !other.is_in_order || !self.can_be_full && other.can_be_full;
        self.can_be_full |= other.can_be_full;
        self.is_in_order &= other.is_in_order;
        let before = (self.items.len(), self.rest.is_some());
        let keys: Vec<Key> = self.items.keys().chain(other.items.keys().filter(|key| !self.items.contains_key(key))).cloned().collect();
        for key in keys {
            let new = other.get(Some(&key), lost);
            if !self.items.contains_key(&key) {
                self.items.insert(key.clone(), self.get(Some(&key), lost));
            }
            has_changed |= self.items.get_mut(&key).is_some_and(|own| own.join(&new, lost));
        }
        if let Some(rest) = other.rest() {
            has_changed |= self.add_rest(rest, lost);
        }
        self.is_over_limit = self.items.len() > LIMIT;
        self.shorten(lost);

        has_changed || before != (self.items.len(), self.rest.is_some())
    }
}
