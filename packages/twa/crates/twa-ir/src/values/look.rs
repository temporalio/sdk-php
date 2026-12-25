use super::dereference::{Followed, has_cells};
use super::language::Language;
use super::place::global;
use super::state::State;
use super::table::Values;
use crate::graph::{Base, Constant, Key, Link, Nothing, Operand, Place};
use crate::value::{Atom, Content, Kinds, Value};

pub(super) fn has_text(content: &Content) -> bool {
    content.kinds().has(Kinds::TEXT) || content.constants().any(|constant| matches!(constant, Constant::Text(_)))
}

impl<L: Language> Values<'_, L> {
    pub(super) fn look(&self, state: &State, operand: &Operand) -> Value {
        match operand {
            Operand::Register(register) => {
                let absent = Value::constant(Constant::Absent);

                state.refined(state.registers.get(register).unwrap_or(&absent), self.language)
            }
            Operand::Slot(slot) => self.look_through(state, state.refined(&state.slots[*slot], self.language)),
            Operand::Constant(constant) => Value::constant(constant.clone()),
            Operand::Function(function) => Value::function(*function),
        }
    }

    pub(super) fn look_place(&self, state: &State, place: &Place<Nothing>) -> Value {
        let base = match &place.base {
            Base::Slot(slot) => self.look(state, &Operand::Slot(*slot)),
            Base::Value(value) => self.look(state, value),
            Base::Global(name) => self.look_through(state, Value::new(Content::atom(Atom::Cell(global(name))))),
            Base::Late(late) => match *late {},
        };

        place.links.iter().fold(base, |value, link| self.look_link(state, &value, link))
    }

    pub(super) fn look_link(&self, state: &State, value: &Value, link: &Link) -> Value {
        let key = |operand| match self.look(state, operand).content.single() {
            Some(Atom::Constant(constant)) => self.language.key(constant),
            _ => None,
        };
        let raw = match link {
            Link::Field(name) => {
                let key = key(name);
                let found = self.look_through(state, self.look_field(value, key.as_ref(), &mut vec![]));

                return self.read_as_typed(&value.content, key.as_ref(), found);
            }
            Link::Index(index) => self.look_index(value, key(index).as_ref(), &mut vec![]),
            Link::Append => return Value::default(),
        };

        self.look_through(state, raw)
    }

    pub(super) fn look_through(&self, state: &State, raw: Value) -> Value {
        let mut value = raw;
        let mut followed = Followed::default();
        while has_cells(&value) {
            let (pointer, direct) = followed.next(&value);
            let known = pointer.name.and_then(|name| state.known.get(&(name, Key::Content)));
            value = match known {
                Some(known) => state.refined(&known.value, self.language),
                None => self.look_field(&pointer, Some(&Key::Content), &mut vec![]),
            };
            value.join(&direct, &mut vec![]);
        }

        value
    }

    pub(super) fn look_field(&self, pointer: &Value, key: Option<&Key>, lost: &mut Vec<Atom>) -> Value {
        let content = &pointer.content;
        let mut found = Value::default();
        for atom in content.atoms() {
            let mut value = match atom.place() {
                Some(site) => self.heap.load(site, key, |object, wild| self.outside_field(object, key, wild), lost),
                None => Value::constant(Constant::Absent),
            };
            if let Atom::Object(_, class) = atom
                && value.content.has(&Constant::Absent)
            {
                value.content = value.content.split(|atom| matches!(atom, Atom::Constant(Constant::Absent))).1;
                value.content.join(&self.language.absent_field(class), lost);
            }
            found.join(&value, lost);
        }
        let origins = pointer.origins.part(key);
        for class in content.classes() {
            let wild = &self.heap.wild;
            let kept = key.map_or_else(|| wild.content.clone(), |key| self.language.admitted(class, key, &wild.content));
            found.join(&Value { content: kept, ..wild.clone() }, lost);
            let content = key.map_or_else(Content::any_or_absent, |key| self.language.field(class, key));
            found.join(&Value { origins: origins.clone(), ..Value::new(content) }, lost);
        }
        if content.kinds().has(Kinds::OBJECT) {
            found.join(&self.heap.wild, lost);
            found.join(&Value { origins, ..Value::new(Content::any_or_absent()) }, lost);
        }
        if !(content.kinds() & !Kinds::OBJECT).is_empty() || content.array().is_some() {
            found.join(&Value::constant(Constant::Absent), lost);
        }

        found.unnamed()
    }

    pub(super) fn look_index(&self, container: &Value, key: Option<&Key>, lost: &mut Vec<Atom>) -> Value {
        let content = &container.content;
        let mut found = content.array().map(|shape| shape.get(key, lost)).unwrap_or_default();
        if content.kinds().has(Kinds::ARRAY) || content.has_objects() {
            found.join(&Value::new(self.heap.wild.content.clone()), lost);
            found.join(&Value { origins: container.origins.part(key), ..Value::new(Content::any()) }, lost);
        }
        if has_text(content) {
            found.join(&Value { origins: container.origins.part(key), ..Value::new(Content::any_of(Kinds::TEXT)) }, lost);
        }
        if content.is_open() || !content.atoms().is_empty() {
            found.join(&Value::constant(Constant::Absent), lost);
        }

        found.unnamed()
    }
}
