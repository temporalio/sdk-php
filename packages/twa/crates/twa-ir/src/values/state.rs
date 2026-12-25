use crate::graph::{Constant, Key, Register};
use crate::value::{Atom, Classes, Content, NameId, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Known {
    pub(super) pointer: Content,
    pub(super) value: Value,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub(super) registers: BTreeMap<Register, Value>,
    pub(super) slots: Vec<Value>,
    pub(super) known: BTreeMap<(NameId, Key), Known>,
    pub(super) facts: BTreeMap<NameId, Content>,
    pub(super) error: Value,
}

impl State {
    pub fn registers(&self) -> impl Iterator<Item = (Register, &Value)> {
        self.registers.iter().map(|(register, value)| (*register, value))
    }

    pub fn slots(&self) -> &[Value] {
        &self.slots
    }

    pub fn known(&self) -> impl Iterator<Item = (NameId, &Key, &Value)> {
        self.known.iter().map(|((pointer, key), known)| (*pointer, key, &known.value))
    }

    pub fn facts(&self) -> impl Iterator<Item = (NameId, &Content)> {
        self.facts.iter().map(|(name, content)| (*name, content))
    }

    pub(super) fn refined<C: Classes + ?Sized>(&self, value: &Value, classes: &C) -> Value {
        match value.name.and_then(|name| self.facts.get(&name)) {
            Some(fact) if *fact != value.content => Value { content: value.content.meet(fact, classes), ..value.clone() },
            _ => value.clone(),
        }
    }

    pub(super) fn refine<C: Classes + ?Sized>(&mut self, classes: &C) {
        let known = self.known.values_mut().map(|known| &mut known.value);
        for value in self.registers.values_mut().chain(&mut self.slots).chain(known) {
            if let Some(fact) = value.name.and_then(|name| self.facts.get(&name)).filter(|fact| **fact != value.content) {
                value.content = value.content.meet(fact, classes);
            }
        }
    }

    pub(super) fn widen(&mut self, other: &Self, is_wide: bool, lost: &mut Vec<Atom>) -> bool {
        let absent = Value::constant(Constant::Absent);
        let mut has_changed = false;
        let missing: Vec<Register> = other.registers.keys().filter(|register| !self.registers.contains_key(register)).copied().collect();
        for register in missing {
            self.registers.insert(register, absent.clone());
            has_changed = true;
        }
        for (register, value) in &mut self.registers {
            has_changed |= value.widen(other.registers.get(register).unwrap_or(&absent), is_wide, lost);
        }
        for (value, new) in self.slots.iter_mut().zip(&other.slots) {
            has_changed |= value.widen(new, is_wide, lost);
        }
        let count = self.known.len();
        self.known.retain(|place, _| other.known.contains_key(place));
        for (place, own) in &mut self.known {
            let new = &other.known[place];
            has_changed |= own.value.widen(&new.value, is_wide, lost) | own.pointer.widen(&new.pointer, is_wide, lost);
        }
        has_changed |= count != self.known.len();
        let count = self.facts.len();
        self.facts.retain(|name, _| other.facts.contains_key(name));
        for (name, own) in &mut self.facts {
            has_changed |= own.widen(&other.facts[name], is_wide, lost);
        }

        has_changed || count != self.facts.len()
    }
}
