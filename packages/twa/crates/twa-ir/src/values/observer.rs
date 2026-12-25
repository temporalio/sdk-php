use super::cells::Reached;
use super::context::ContextKey;
use super::language::{Facts, Language};
use super::state::State;
use super::table::Values;
use crate::effect::Effect;
use crate::engine::ContextId;
use crate::graph::{End, Instruction, Key, Line, Link, Nothing, Operand, Place, Row, Site, Step};
use crate::value::Value;

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub context: ContextId,
    pub site: Site,
    pub line: Line,
}

pub trait View {
    fn value(&self, operand: &Operand) -> Value;

    fn part(&self, value: &Value, link: &Link) -> Value;

    fn effect(&self, row: &Row, operands: &[Operand]) -> Effect;

    fn can_warn(&self, instruction: &Instruction<Nothing>) -> bool;

    fn cells(&self, place: &Place<Nothing>) -> Vec<Reached>;

    fn context(&self) -> &ContextKey;

    fn state(&self) -> &State;

    fn is_outside(&self, site: Site) -> bool;
}

pub trait Observer {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View);

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        let _ = (spot, end, view);
    }
}

pub(super) struct Snapshot<'a, 'b, L: Language> {
    pub(super) values: &'a Values<'b, L>,
    pub(super) state: &'a State,
    pub(super) context: ContextId,
}

impl<L: Language> View for Snapshot<'_, '_, L> {
    fn value(&self, operand: &Operand) -> Value {
        self.values.look(self.state, operand)
    }

    fn part(&self, value: &Value, link: &Link) -> Value {
        self.values.look_link(self.state, value, link)
    }

    fn effect(&self, row: &Row, operands: &[Operand]) -> Effect {
        let contents: Vec<_> = operands.iter().map(|operand| self.value(operand).content).collect();

        self.values.language.effect(row, &contents)
    }

    fn can_warn(&self, instruction: &Instruction<Nothing>) -> bool {
        let read = |operand: &Operand| self.value(operand);
        let field = |operand: &Operand, key: &Key| self.values.look_through(self.state, self.values.look_field(&self.value(operand), Some(key), &mut vec![]));
        let place = |place: &Place<Nothing>| self.values.look_place(self.state, place);
        let key = self.context();
        let facts = Facts { function: key.function, class: key.class.as_ref(), read: &read, field: &field, place: &place };

        self.values.language.warns(instruction, &facts)
    }

    fn cells(&self, place: &Place<Nothing>) -> Vec<Reached> {
        self.values.cells(self.state, place)
    }

    fn context(&self) -> &ContextKey {
        self.values.contexts.key(self.context)
    }

    fn state(&self) -> &State {
        self.state
    }

    fn is_outside(&self, site: Site) -> bool {
        self.values.heap.is_escaped(site)
    }
}
