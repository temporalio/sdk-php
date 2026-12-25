use super::language::Language;
use super::machine::Machine;
use crate::graph::{Constant, Key, Link, Operand};
use crate::value::{Atom, Content, Kinds, Shape};

fn is_refused(container: &Content, link: &Link) -> bool {
    let is_empty = |constant: &Constant| matches!(constant, Constant::Null | Constant::Absent | Constant::Bool(false));
    match link {
        Link::Field(_) => {
            let has_others = !(container.kinds() & !Kinds::OBJECT).is_empty() || container.array().is_some();

            has_others || container.atoms().iter().any(|atom| !matches!(atom, Atom::Object(..)))
        }
        Link::Index(_) | Link::Append => {
            let has_scalars = !(container.kinds() & !(Kinds::ARRAY | Kinds::OBJECT)).is_empty();
            let is_full = matches!(link, Link::Append) && (container.kinds().has(Kinds::ARRAY) || container.array().is_some_and(Shape::can_be_full));

            is_full
                || has_scalars
                || container.atoms().iter().any(|atom| atom.kind().has(Kinds::FUNCTION))
                || container.constants().any(|constant| !is_empty(constant))
        }
    }
}

fn is_no_key(content: &Content) -> bool {
    !(content.kinds() & (Kinds::ARRAY | Kinds::OBJECT | Kinds::FUNCTION)).is_empty()
        || !content.classes().is_empty()
        || content.array().is_some()
        || content.atoms().iter().any(|atom| !atom.is_constant())
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn check_container(&mut self, container: &Content, link: &Link) {
        if is_refused(container, link) {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }
    }

    pub(super) fn check_key(&mut self, container: &Content, key: &Content) {
        let has_items = container.array().is_some() || !(container.kinds() & !Kinds::OBJECT).is_empty() || container.constants().next().is_some();
        if has_items && is_no_key(key) {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }
    }

    pub(super) fn index_key(&mut self, container: &Content, operand: &Operand) -> Option<Key> {
        let key = self.read(operand).content;
        self.check_key(container, &key);

        self.key(operand)
    }
}
