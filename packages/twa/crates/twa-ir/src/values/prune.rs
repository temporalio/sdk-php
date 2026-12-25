use super::state::State;
use crate::engine::Live;
use crate::graph::{BlockId, Constant};
use crate::hash::Map;
use crate::value::{NameId, NameKey, Names, Value};

struct Held<'a> {
    names: &'a Names,
    is_held: Map<NameId, bool>,
}

impl State {
    pub(super) fn prune(&mut self, target: BlockId, live: &Live, names: &Names) {
        self.registers.retain(|register, _| live.has_register(target, *register));
        for (slot, value) in self.slots.iter_mut().enumerate() {
            if !live.has_slot(target, slot) {
                *value = Value::constant(Constant::Absent);
            }
        }
        let mut held = Held { names, is_held: Map::default() };
        for value in self.registers.values().chain(&self.slots) {
            held.add(value.name);
        }
        let mut count = usize::MAX;
        while count != held.is_held.len() {
            count = held.is_held.len();
            for ((pointer, _), known) in &self.known {
                if held.has(*pointer) {
                    held.add(known.value.name);
                }
            }
        }
        self.known.retain(|(pointer, _), _| held.has(*pointer));
        self.facts.retain(|name, _| held.has(*name));
    }
}

impl Held<'_> {
    fn add(&mut self, name: Option<NameId>) {
        if let Some(name) = name {
            self.is_held.insert(name, true);
        }
    }

    fn has(&mut self, name: NameId) -> bool {
        if let Some(is_held) = self.is_held.get(&name) {
            return *is_held;
        }
        let key = self.names.key(name).clone();
        match &*key {
            NameKey::Constant(_) | NameKey::Function(_) => true,
            NameKey::Visit(..) => false,
            NameKey::Part(whole, _) => self.has(*whole),
            NameKey::Row(_, operands) => operands.iter().all(|operand| self.has(*operand)),
        }
    }
}
