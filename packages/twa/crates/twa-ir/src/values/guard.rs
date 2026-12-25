use super::dereference::cells;
use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use crate::graph::{Key, Name};
use crate::value::{Atom, Content, Kinds, Value};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Guard {
    Field(Name, Key),
    Global(Name),
    Outside,
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn field_guards(&self, owner: &Content, key: Option<&Key>) -> Vec<Guard> {
        let Some(key) = key else { return vec![Guard::Outside] };
        let own = owner.atoms().iter().filter_map(|atom| match atom {
            Atom::Object(_, class) => Some(class),
            _ => None,
        });

        own.chain(owner.classes()).map(|class| Guard::Field(class.clone(), key.clone())).filter(|guard| !self.keeps(guard, &Content::any())).collect()
    }

    pub(super) fn keeps(&self, guard: &Guard, value: &Content) -> bool {
        *guard != Guard::Outside && self.values.language.keeps(guard, value)
    }

    pub(super) fn guard(&mut self, pointer: &Value, guards: Vec<Guard>, result: &mut Option<Value>) {
        if guards.is_empty() {
            return;
        }
        let pointer = cells(pointer).0;
        for site in pointer.content.atoms().iter().filter_map(Atom::place) {
            let own = &mut self.values.heap.objects.entry(site).or_default().guards;
            let count = own.len();
            own.extend(guards.iter().cloned());
            if own.len() != count {
                self.work.wake(&Fact::Object(site));
            }
        }
        let value = self.dereference(pointer.clone());
        if !guards.iter().all(|guard| self.keeps(guard, &value.content)) {
            self.assign(pointer, value, result);
        }
    }

    pub(super) fn guarded(&mut self, pointer: &Value, value: Value, result: &mut Option<Value>) -> Value {
        let mut is_kept = true;
        for site in pointer.content.atoms().iter().filter_map(Atom::place) {
            self.work.read(Fact::Object(site));
            is_kept &= self.values.heap.objects.get(&site).is_none_or(|cell| cell.guards.iter().all(|guard| self.keeps(guard, &value.content)));
        }
        if is_kept {
            return value;
        }
        self.run_accessor(&value);
        self.raise_unknown(Content::any_of(Kinds::OBJECT));
        let mut accepted = value.unnamed();
        self.join(&mut accepted, &Value::new(Content::any()));
        let accepted = self.settle(accepted);
        *result = Some(accepted.clone());

        accepted
    }

    pub(super) fn lent_cell(&mut self, raw: Value) -> Value {
        if raw.content.kinds() == Kinds::ALL { self.outside_cell(raw) } else { raw }
    }

    pub(super) fn outside_cell(&mut self, raw: Value) -> Value {
        let direct = cells(&raw).1;
        if direct.content.is_nothing() {
            return raw;
        }
        let cell = self.new_cell(&direct);
        self.guard(&cell, vec![Guard::Outside], &mut None);
        self.escape([cell.clone()]);

        self.either(raw, &cell)
    }
}
