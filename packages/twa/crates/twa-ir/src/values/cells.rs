use super::language::Language;
use super::state::State;
use super::table::Values;
use crate::graph::{Base, Key, Link, Nothing, Operand, Place, Site};
use crate::value::{Atom, Content, Origin, Value};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    Object(Site),
    Given(Origin),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub owner: Owner,
    pub key: Option<Key>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    pub cells: BTreeSet<Cell>,
    pub is_certain: bool,
    pub is_whole: bool,
}

impl Cell {
    pub fn can_be(&self, other: &Self) -> bool {
        self.owner == other.owner && (self.key == other.key || self.key.is_none() || other.key.is_none())
    }
}

impl Reached {
    pub(crate) fn of(pointer: &Value, key: Option<&Key>) -> Self {
        let atoms = pointer.content.atoms().iter().filter_map(Atom::place).map(Owner::Object);
        let is_open = !pointer.content.classes().is_empty() || pointer.content.is_open();
        let given = pointer.origins.iter().filter(|_| is_open).cloned().map(Owner::Given);
        let cells: BTreeSet<_> = atoms.chain(given).map(|owner| Cell { owner, key: key.cloned() }).collect();
        let is_certain = cells.len() == 1 && key.is_some() && pointer.content.single().is_some();

        Self { cells, is_certain, is_whole: true }
    }
}

impl<L: Language> Values<'_, L> {
    pub(super) fn cells(&self, state: &State, place: &Place<Nothing>) -> Vec<Reached> {
        let mut found = vec![];
        let base = match &place.base {
            Base::Slot(slot) => state.slots[*slot].clone(),
            Base::Global(name) => Value::new(Content::atom(Atom::Cell(super::place::global(name)))),
            Base::Value(value) => self.look(state, value),
            Base::Late(late) => match *late {},
        };
        let mut container = self.opened(state, base, &mut found);
        for link in &place.links {
            let value = match link {
                Link::Field(key) => {
                    let key = self.key_of(state, key);
                    found.push(Reached::of(&container, key.as_ref()));

                    self.known_field(state, &container, key.as_ref())
                }
                Link::Index(key) => {
                    found.iter_mut().for_each(|reached| reached.is_whole = false);

                    self.look_index(&container, self.key_of(state, key).as_ref(), &mut vec![])
                }
                Link::Append => {
                    found.iter_mut().for_each(|reached| reached.is_whole = false);

                    Value::default()
                }
            };
            container = self.opened(state, value, &mut found);
        }

        found
    }

    fn opened(&self, state: &State, value: Value, found: &mut Vec<Reached>) -> Value {
        let (pointer, _) = super::dereference::cells(&value);
        if pointer.content.is_nothing() {
            return value;
        }
        found.push(Reached::of(&pointer, Some(&Key::Content)));

        self.look_through(state, value)
    }

    fn known_field(&self, state: &State, container: &Value, key: Option<&Key>) -> Value {
        let known = container.name.zip(key.cloned()).and_then(|place| state.known.get(&place));

        known.map_or_else(|| self.look_field(container, key, &mut vec![]), |known| state.refined(&known.value, self.language))
    }

    fn key_of(&self, state: &State, operand: &Operand) -> Option<Key> {
        match self.look(state, operand).content.single() {
            Some(Atom::Constant(constant)) => self.language.key(constant),
            _ => None,
        }
    }
}
