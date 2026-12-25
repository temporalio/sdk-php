use super::inline::NO_CONTEXT;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Argument, Base, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Place, Reach};
use twa_ir::values::{Bound, BoundRoutine};

pub(super) struct Rename<'a> {
    pub registers: usize,
    pub blocks: usize,
    pub slots: &'a [Operand],
    pub own: &'a BoundRoutine,
    pub bound: &'a Bound,
}

impl Rename<'_> {
    pub fn operand(&self, operand: &Operand) -> Operand {
        match operand {
            Operand::Register(register) => Operand::Register(register + self.registers),
            Operand::Slot(slot) => self.slots[*slot].clone(),
            Operand::Constant(_) => operand.clone(),
            Operand::Function(function) => Operand::Function(self.context(*function)),
        }
    }

    pub fn instruction(&self, instruction: &Instruction<Nothing>) -> Instruction<Nothing> {
        match instruction {
            Instruction::Load(place, row) => Instruction::Load(self.place(place), row.clone()),
            Instruction::Store(place, value) => Instruction::Store(self.place(place), self.operand(value)),
            Instruction::Refer(place) => Instruction::Refer(self.place(place)),
            Instruction::Bind(place, cell) => Instruction::Bind(self.place(place), self.operand(cell)),
            Instruction::Unset(place) => Instruction::Unset(self.place(place)),
            Instruction::Compute(row, operands) => Instruction::Compute(row.clone(), self.operands(operands)),
            Instruction::New(creation) => Instruction::New(self.creation(creation)),
            Instruction::Call(target, arguments) => Instruction::Call(self.operand(target), arguments.iter().map(|argument| self.argument(argument)).collect()),
            Instruction::Unknown { kind, reason, reach } => {
                let reach = match reach {
                    Reach::Values(values) => Reach::Values(self.operands(values)),
                    Reach::Places(values, places) => Reach::Places(self.operands(values), places.iter().map(|place| self.place(place)).collect()),
                    Reach::Nothing | Reach::Frame => reach.clone(),
                };

                Instruction::Unknown { kind: kind.clone(), reason: reason.clone(), reach }
            }
            Instruction::Late(late) => match *late {},
        }
    }

    pub fn end(&self, end: &End) -> End {
        match end {
            End::Jump(next) => End::Jump(next + self.blocks),
            End::Branch { condition, then, otherwise } => {
                End::Branch { condition: self.operand(condition), then: then + self.blocks, otherwise: otherwise + self.blocks }
            }
            End::Suspend { value, key, delegates, into, next } => End::Suspend {
                value: self.operand(value),
                key: key.as_ref().map(|key| self.operand(key)),
                delegates: *delegates,
                into: into + self.registers,
                next: next + self.blocks,
            },
            End::Return(value) => End::Return(self.operand(value)),
            End::Throw(value) => End::Throw(self.operand(value)),
            End::Exit(value) => End::Exit(self.operand(value)),
        }
    }

    fn operands(&self, operands: &[Operand]) -> Vec<Operand> {
        operands.iter().map(|operand| self.operand(operand)).collect()
    }

    fn argument(&self, argument: &Argument) -> Argument {
        match argument {
            Argument::Value(value) => Argument::Value(self.operand(value)),
            Argument::Named(name, value) => Argument::Named(name.clone(), self.operand(value)),
            Argument::Spread(value) => Argument::Spread(self.operand(value)),
        }
    }

    fn creation(&self, creation: &Creation) -> Creation {
        match creation {
            Creation::Object { class, fields } => {
                Creation::Object { class: class.clone(), fields: fields.iter().map(|(name, value)| (name.clone(), self.operand(value))).collect() }
            }
            Creation::Closure { function, captures } => Creation::Closure { function: self.context(*function), captures: self.operands(captures) },
            Creation::Method { owner, targets } => {
                let targets = targets.iter().map(|(class, function)| (class.clone(), self.context(*function))).collect();

                Creation::Method { owner: self.operand(owner), targets }
            }
        }
    }

    fn place(&self, place: &Place<Nothing>) -> Place<Nothing> {
        let base = match &place.base {
            Base::Slot(slot) => match &self.slots[*slot] {
                Operand::Slot(slot) => Base::Slot(*slot),
                value => Base::Value(value.clone()),
            },
            Base::Global(name) => Base::Global(name.clone()),
            Base::Value(value) => Base::Value(self.operand(value)),
            Base::Late(late) => match *late {},
        };
        let links = place.links.iter().map(|link| match link {
            Link::Index(key) => Link::Index(self.operand(key)),
            Link::Append => Link::Append,
            Link::Field(name) => Link::Field(self.operand(name)),
        });

        Place { base, links: links.collect() }
    }

    fn context(&self, function: FunctionId) -> FunctionId {
        let is_own = |context: &ContextId| self.bound.routine(*context).key.function == function;
        let mut contexts: BTreeSet<_> = self.own.calls.values().flatten().copied().filter(is_own).collect();
        if contexts.is_empty() {
            contexts = (0..).map(ContextId).zip(self.bound.routines()).map(|(context, _)| context).filter(is_own).collect();
        }

        contexts.first().filter(|_| contexts.len() == 1).map_or(NO_CONTEXT, |context| FunctionId(context.0))
    }
}
