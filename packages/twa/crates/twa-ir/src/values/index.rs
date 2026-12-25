use super::dereference::has_cells;
use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use super::writes::Writes;
use crate::graph::{Constant, Key, Operand};
use crate::value::{Atom, Content, Kinds, Shape, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Edit {
    Add,
    Replace,
    Remove,
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn key(&mut self, operand: &Operand) -> Option<Key> {
        match self.read(operand).content.single() {
            Some(Atom::Constant(constant)) => self.values.language.key(constant),
            _ => None,
        }
    }

    pub(super) fn raw_index(&mut self, container: &Value, key: Option<&Key>) -> Value {
        if container.content.is_open() || container.content.has_objects() {
            self.work.read(Fact::Outside);
        }
        let mut lost = std::mem::take(&mut self.values.lost);
        let mut found = self.values.look_index(container, key, &mut lost);
        self.values.lost = lost;
        if !has_cells(&found) && !container.content.has_objects() {
            found.name = container.name.zip(key).map(|(whole, key)| self.values.names.part(whole, key));
        }
        let found = self.settle(found);

        self.refined(&found)
    }

    pub(super) fn with_item(&mut self, container: &Value, key: Option<Option<&Key>>, item: Value, edit: Edit) -> Value {
        let mut origins = container.origins.clone();
        if container.content.kinds().has(Kinds::ARRAY) || container.content.has_objects() {
            origins.join(&item.origins.below());
            self.lend(&item);
            self.write(&Writes { reaches_outside: true, ..Writes::default() });
        }
        let lost = &mut self.values.lost;
        let change = |shape: &mut Shape, lost: &mut Vec<_>| match (key, edit) {
            (Some(key), Edit::Remove) => shape.remove(key, lost),
            (Some(key), Edit::Replace) => shape.replace(key, item.clone(), lost),
            (Some(key), Edit::Add) => shape.set(key, item.clone(), lost),
            (None, _) => shape.push(item.clone(), lost),
        };
        let is_empty = |atom: &Atom| matches!(atom, Atom::Constant(Constant::Null | Constant::Absent | Constant::Bool(false)));
        let (empty, mut content) = container.content.split(|atom| edit == Edit::Add && is_empty(atom));
        let mut shapes = vec![];
        if let Some(shape) = container.content.array() {
            shapes.push(shape.clone());
        }
        if !empty.is_nothing() {
            shapes.push(Shape::default());
        }
        content = content.without_shape();
        for mut shape in shapes {
            change(&mut shape, lost);
            content.join(&Content::shape(shape), lost);
        }
        if content.constants().any(|constant| matches!(constant, Constant::Text(_))) {
            content.join(&Content::any_of(Kinds::TEXT), lost);
        }
        if empty.has(&Constant::Bool(false)) {
            content.join(&Content::constant(Constant::Bool(false)), lost);
        }

        self.settle(Value { content, name: None, origins })
    }
}
