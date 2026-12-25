use super::language::Language;
use super::state::State;
use super::table::{Fact, Values};
use crate::engine::{ContextId, Work};
use crate::graph::{Constant, Operand, Site};
use crate::value::{Atom, Content, Origins, Source, Value};

pub(super) struct Machine<'a, 'b, L: Language> {
    pub(super) values: &'a mut Values<'b, L>,
    pub(super) state: &'a mut State,
    pub(super) work: &'a mut Work<Fact>,
    pub(super) context: ContextId,
    pub(super) site: Site,
    pub(super) count: u32,
    pub(super) raised: Option<State>,
    pub(super) foreign_writes: u32,
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn settle(&mut self, value: Value) -> Value {
        let own = match value.content.single() {
            Some(Atom::Constant(constant)) => Some(self.values.names.constant(constant)),
            Some(Atom::Function(function)) => Some(self.values.names.function(*function)),
            _ => None,
        };
        if own.is_some() {
            return Value { name: own, ..value };
        }
        if let Some(name) = value.name {
            self.state.facts.entry(name).or_insert_with(|| value.content.clone());

            return value;
        }
        let name = self.values.names.visit(self.site, self.count);
        self.count += 1;
        self.state.facts.insert(name, value.content.clone());

        Value { name: Some(name), ..value }
    }

    pub(super) fn refined(&self, value: &Value) -> Value {
        self.state.refined(value, self.values.language)
    }

    pub(super) fn read(&mut self, operand: &Operand) -> Value {
        match operand {
            Operand::Register(register) => match self.state.registers.get(register) {
                Some(value) => self.refined(value),
                None => self.settle(Value::constant(Constant::Absent)),
            },
            Operand::Slot(slot) => {
                let raw = self.slot(*slot);

                self.dereference(raw)
            }
            Operand::Constant(constant) => self.settle(Value::constant(constant.clone())),
            Operand::Function(function) => self.settle(Value::function(*function)),
        }
    }

    pub(super) fn read_raw(&mut self, operand: &Operand) -> Value {
        match operand {
            Operand::Slot(slot) => self.slot(*slot),
            Operand::Register(_) | Operand::Constant(_) | Operand::Function(_) => self.read(operand),
        }
    }

    pub(super) fn read_all<'c>(&mut self, operands: impl IntoIterator<Item = &'c Operand>) -> Vec<Value> {
        operands.into_iter().map(|operand| self.read(operand)).collect()
    }

    pub(super) fn slot(&mut self, slot: usize) -> Value {
        let value = match self.state.slots[slot].name {
            Some(_) => self.refined(&self.state.slots[slot]),
            None => self.settle(self.state.slots[slot].clone()),
        };
        self.state.slots[slot] = value.clone();

        value
    }

    pub(super) fn join(&mut self, value: &mut Value, other: &Value) {
        value.join(other, &mut self.values.lost);
    }

    pub(super) fn raise(&mut self, value: &Value) {
        if !value.content.is_nothing() {
            self.values.record.raises.insert((self.context, self.site));
        }
        let mut raised = self.raised.take();
        let mut error = Value::default();
        self.join(&mut error, &value.clone().unnamed());
        self.join_raised(&mut raised, State { error, ..self.state.clone() });
        self.raised = raised;
    }

    pub(super) fn join_raised(&mut self, raised: &mut Option<State>, state: State) {
        match raised {
            Some(own) => {
                own.widen(&state, false, &mut self.values.lost);
                own.error.join(&state.error, &mut self.values.lost);
            }
            None => *raised = Some(state),
        }
    }

    pub(super) fn raise_unknown(&mut self, content: Content) {
        self.raise(&Value { origins: Origins::from(Source::Step(self.site)), ..Value::new(content) });
    }
}
