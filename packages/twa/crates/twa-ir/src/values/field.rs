use super::dereference::has_cells;
use super::language::Language;
use super::machine::Machine;
use super::place::has_globals;
use super::state::Known;
use super::table::Fact;
use super::writes::Writes;
use crate::graph::{Key, Operand};
use crate::value::{Atom, Source, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn raw_field(&mut self, pointer: &Value, key: Option<&Key>) -> Value {
        let place = pointer.name.zip(key.cloned());
        if let Some(known) = place.as_ref().and_then(|place| self.state.known.get(place)) {
            let value = known.value.clone();

            return self.refined(&value);
        }
        for site in pointer.content.atoms().iter().filter_map(Atom::place) {
            self.work.read(Fact::Object(site));
        }
        if self.values.is_outside(&pointer.content) {
            self.work.read(Fact::Outside);
        }
        let mut lost = std::mem::take(&mut self.values.lost);
        let found = self.values.look_field(pointer, key, &mut lost);
        self.values.lost = lost;
        let found = self.settle(found);
        if let Some(place) = place {
            self.state.known.insert(place, Known { pointer: pointer.content.clone(), value: found.clone() });
        }

        found
    }

    pub(super) fn read_field(&mut self, operand: &Operand, key: &Key) -> Value {
        let pointer = self.read(operand);
        let raw = self.raw_field(&pointer, Some(key));

        self.dereference(raw)
    }

    pub(super) fn store_field(&mut self, pointer: &Value, key: Option<&Key>, value: &Value) {
        let mut writes = Writes { reaches_outside: self.values.is_outside(&pointer.content), ..Writes::default() };
        for site in pointer.content.atoms().iter().filter_map(Atom::place) {
            writes.places.insert((site, key.cloned()));
            self.work.read(Fact::Object(site));
            let own = self.values.cut(value, Source::Field(site, key.cloned()));
            if self.values.heap.store(site, key, own, &mut self.values.lost) {
                self.work.wake(&Fact::Object(site));
            }
        }
        if writes.reaches_outside || has_globals(&pointer.content) {
            self.lend(value);
        }
        let is_same = |own: &Key| key.is_none_or(|key| key == own);
        let is_hit = |known: &Known| {
            let is_shared = known.pointer.atoms().iter().filter_map(Atom::place).any(|site| writes.places.contains(&(site, key.cloned())));

            is_shared || writes.reaches_outside && self.values.is_outside(&known.pointer)
        };
        self.state.known.retain(|(_, own), known| !(is_same(own) && is_hit(known)));
        if writes.reaches_outside {
            self.values.read_reach(self.state, self.work);
        }
        self.add_writes(&writes);
        if let Some(place) = pointer.name.zip(key.cloned()).filter(|_| pointer.content.is_pointer()) {
            let value = self.settle(value.clone());
            self.state.known.insert(place, Known { pointer: pointer.content.clone(), value });
        }
    }

    pub(super) fn lend(&mut self, value: &Value) {
        let shared = self.values.cut(value, Source::Outside).origins;
        let has_changed = if has_cells(value) { self.values.heap.add_wild_cells(shared) } else { self.values.heap.wild.origins.join(&shared) };
        if has_changed {
            self.work.wake(&Fact::Outside);
        }
        self.escape([value.clone()]);
    }

    pub(super) fn add_writes(&mut self, writes: &Writes) {
        let context = self.values.contexts.get_mut(self.context);
        if context.writes.join(writes) {
            let is_outside = context.is_outside;
            self.work.wake(&Fact::Written(self.context));
            if is_outside {
                self.values.add_outside_writes(writes, self.work);
            }
        }
    }
}
