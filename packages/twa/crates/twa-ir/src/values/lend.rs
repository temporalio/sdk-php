use super::dereference::cells;
use super::guard::Guard;
use super::language::Language;
use super::machine::Machine;
use crate::graph::Constant;
use crate::value::{Content, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn lend_slots(&mut self) {
        let function = self.values.contexts.key(self.context).function;
        let receiver = self.values.flow_of(function).routine.receiver;
        for index in 0..self.state.slots.len() {
            let raw = self.slot(index);
            if receiver != Some(index) {
                let lent = self.lent(raw);
                self.state.slots[index] = self.either(lent, &Value::new(Content::any_or_absent()));
            }
        }
    }

    pub(super) fn lent(&mut self, raw: Value) -> Value {
        let (own, mut direct) = cells(&raw);
        if direct.content.has(&Constant::Absent) {
            direct.content = direct.content.without(&Constant::Absent);
            direct = direct.unnamed();
            self.join(&mut direct, &Value::constant(Constant::Null));
        }
        if !own.content.is_nothing() {
            self.guard(&own, vec![Guard::Outside], &mut None);
            self.escape([own]);
        }
        if direct.content.is_nothing() {
            return raw;
        }
        let cell = self.outside_cell(direct);

        self.either(raw, &cell)
    }

    pub(super) fn either(&mut self, first: Value, second: &Value) -> Value {
        let mut either = first.unnamed();
        self.join(&mut either, &second.clone().unnamed());

        self.settle(either)
    }
}
