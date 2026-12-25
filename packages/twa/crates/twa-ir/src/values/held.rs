use crate::graph::{Key, Register};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub(super) struct Held {
    pub(super) written: BTreeSet<Key>,
    pub(super) objects: BTreeSet<Register>,
    pub(super) methods: BTreeSet<Register>,
    pub(super) possible: BTreeSet<Register>,
}

impl Held {
    pub(super) fn object(register: Register) -> Self {
        let mut held = Self::default();
        held.add_object(register);

        held
    }

    pub(super) fn add_object(&mut self, register: Register) {
        self.objects.insert(register);
        self.possible.insert(register);
    }

    pub(super) fn add_method(&mut self, register: Register) {
        self.methods.insert(register);
        self.possible.insert(register);
    }

    pub(super) fn forget(&mut self, register: Register) {
        for registers in [&mut self.objects, &mut self.methods, &mut self.possible] {
            registers.remove(&register);
        }
    }

    pub(super) fn lose(&mut self) {
        for registers in [&mut self.objects, &mut self.methods, &mut self.possible] {
            registers.clear();
        }
    }

    pub(super) fn join(&mut self, other: &Self) -> bool {
        let count = |held: &Self| (held.written.len(), held.objects.len(), held.methods.len(), held.possible.len());
        let before = count(self);
        self.written.retain(|key| other.written.contains(key));
        self.objects.retain(|register| other.objects.contains(register));
        self.methods.retain(|register| other.methods.contains(register));
        self.possible.extend(&other.possible);

        before != count(self)
    }
}
