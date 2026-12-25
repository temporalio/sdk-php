use super::language::Language;
use super::machine::Machine;
use super::place::Change;
use crate::effect::Effect;
use crate::graph::{Constant, End, Instruction, Nothing, Reach, Step};
use crate::value::{Content, Kinds, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn run(&mut self, step: &Step<Nothing>) -> bool {
        let Some(value) = self.instruction(&step.instruction) else { return false };
        if value.content.is_nothing() {
            return false;
        }
        if let Some(into) = step.into {
            self.state.registers.insert(into, value);
        }

        true
    }

    fn instruction(&mut self, instruction: &Instruction<Nothing>) -> Option<Value> {
        match instruction {
            Instruction::Load(place, row) => {
                let value = self.load(place, row);
                if value.content.is_nothing() {
                    return None;
                }

                self.compute(row, vec![value])
            }
            Instruction::Store(place, value) => {
                let value = self.read(value);
                let stored = self.change(place, &Change::Assign(value.clone()));

                Some(stored.unwrap_or(value))
            }
            Instruction::Refer(place) => self.change(place, &Change::Refer),
            Instruction::Bind(place, cell) => {
                let cell = self.read_raw(cell);
                let cell = self.outside_cell(cell);
                self.change(place, &Change::Replace(cell.clone()));

                Some(cell)
            }
            Instruction::Unset(place) => {
                self.change(place, &Change::Remove);

                Some(self.settle(Value::constant(Constant::Absent)))
            }
            Instruction::Compute(row, operands) => {
                let operands = self.read_all(operands);

                self.compute(row, operands)
            }
            Instruction::New(creation) => Some(self.create(creation)),
            Instruction::Call(target, arguments) => {
                let target = self.read(target);

                self.call(&target, arguments)
            }
            Instruction::Unknown { reach, .. } => self.unknown(reach),
            Instruction::Late(late) => match *late {},
        }
    }

    fn unknown(&mut self, reach: &Reach<Nothing>) -> Option<Value> {
        let given = match reach {
            Reach::Nothing => {
                self.raise_unknown(Content::any_of(Kinds::OBJECT));

                return Some(self.settle(Value::new(Content::any())));
            }
            Reach::Values(values) => values.iter().map(|value| self.read_raw(value)).collect(),
            Reach::Places(values, places) => {
                let values = values.iter().map(|value| self.read_raw(value)).collect();
                for place in places {
                    self.change(place, &Change::Lend);
                }

                values
            }
            Reach::Frame => {
                self.lend_slots();

                self.state.slots.clone()
            }
        };

        self.apply(&Effect::unknown(Content::any()), given)
    }

    pub(super) fn finish(&mut self, end: &End) -> bool {
        match end {
            End::Jump(_) => true,
            End::Branch { condition, .. } => !self.read(condition).content.is_nothing(),
            End::Suspend { value, key, into, .. } => {
                let value = self.read(value);
                if let Some(key) = key {
                    let key = self.read(key);
                    self.escape([key]);
                }
                let Some(result) = self.suspend(&value) else { return false };
                self.state.registers.insert(*into, result);

                true
            }
            End::Return(value) => {
                let value = self.read(value);
                self.give_back(&value);
                let destroyed = self.destroyed(self.state.slots.iter().chain(self.state.registers.values()).cloned().collect());
                if !destroyed.is_empty() {
                    self.apply(&Effect::unknown(Content::any()), destroyed);
                }

                true
            }
            End::Throw(value) => {
                let value = self.read(value);
                self.raise(&value);

                false
            }
            End::Exit(_) => false,
        }
    }
}
