use super::language::{Facts, Language};
use super::machine::Machine;
use super::place::global;
use super::table::Fact;
use crate::effect::Effect;
use crate::graph::{Constant, Instruction, Key, Nothing, Operand, Place};
use crate::value::{Atom, Content, Value};
use std::cell::RefCell;

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn warns(&mut self, instruction: &Instruction<Nothing>) -> bool {
        if self.error_handler().is_none() {
            return false;
        }
        let key = self.values.contexts.key(self.context);
        let (function, class) = (key.function, key.class.clone());
        let language = self.values.language;
        let machine = RefCell::new(self);
        let read = |operand: &Operand| machine.borrow_mut().read(operand);
        let field = |operand: &Operand, key: &Key| machine.borrow_mut().read_field(operand, key);
        let place = |place: &Place<Nothing>| machine.borrow_mut().peek(place);
        let facts = Facts { function, class: class.as_ref(), read: &read, field: &field, place: &place };

        language.warns(instruction, &facts)
    }

    pub(super) fn run_error_handler(&mut self) {
        if let Some(handler) = self.error_handler() {
            let is_known = handler.content.is_known_callable();
            let effect = if is_known { Effect::calling(Content::any(), [&handler.content]) } else { Effect::unknown(Content::any()) };
            self.apply(&effect, vec![handler]);
        }
    }

    fn error_handler(&mut self) -> Option<Value> {
        let name = self.values.language.error_handler()?;
        let site = global(&name);
        self.work.read(Fact::Object(site));
        if !self.values.heap.objects.contains_key(&site) {
            return None;
        }
        let place = self.global(&name);
        let handler = self.dereference(place);
        let is_nothing = |atom: &Atom| matches!(atom, Atom::Constant(Constant::Absent | Constant::Null));
        let (_, callable) = handler.content.split(is_nothing);

        (!callable.is_nothing()).then_some(Value { content: callable, ..handler })
    }
}
