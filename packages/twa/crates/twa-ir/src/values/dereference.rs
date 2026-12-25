use super::language::Language;
use super::machine::Machine;
use crate::graph::Key;
use crate::value::{Atom, Value};

pub(super) fn cells(value: &Value) -> (Value, Value) {
    let (cells, direct) = value.content.split(|atom| matches!(atom, Atom::Cell(_)));
    let name = value.name.filter(|_| direct.is_nothing());

    (Value { name, ..Value::new(cells) }, Value { content: direct, ..value.clone() })
}

pub(super) fn has_cells(value: &Value) -> bool {
    value.content.atoms().last().is_some_and(|atom| matches!(atom, Atom::Cell(_)))
}

#[derive(Default)]
pub(super) struct Followed(Vec<Atom>);

impl Followed {
    pub(super) fn next(&mut self, value: &Value) -> (Value, Value) {
        let (pointer, direct) = cells(value);
        let (seen, new) = pointer.content.split(|atom| self.0.contains(atom));
        self.0.extend(new.atoms().iter().cloned());

        (if seen.is_nothing() { pointer } else { Value::new(new) }, direct)
    }
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn dereference(&mut self, value: Value) -> Value {
        let mut value = value;
        let mut followed = Followed::default();
        while has_cells(&value) {
            let (pointer, direct) = followed.next(&value);
            let mut found = self.raw_field(&pointer, Some(&Key::Content));
            if !direct.content.is_nothing() {
                self.join(&mut found, &direct.unnamed());
                found = self.settle(found.unnamed());
            }
            value = found;
        }

        value
    }
}
