use super::owner::Owner;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{BlockId, Constant, End, Instruction, Meaning, Nothing, Operand, Register, Step};
use twa_php::language::{Mode, Operator};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filled {
    pub is_sure: bool,
    registers: BTreeSet<Register>,
}

impl Filled {
    pub fn has(&self, operand: &Operand) -> bool {
        matches!(operand, Operand::Register(register) if self.registers.contains(register))
    }

    pub fn after(mut self, owner: &Owner<'_>, step: &Step<Nothing>) -> Self {
        let is_copy = matches!(&step.instruction, Instruction::Compute(row, operands) if row.meaning == Meaning::Copy && self.has(&operands[0]));
        let is_known = is_copy || self.is_sure && owner.loaded(step).is_some();
        self.is_sure |= owner.is_whole_write(step);
        match step.into {
            Some(into) if is_known => {
                self.registers.insert(into);
            }
            Some(into) => {
                self.registers.remove(&into);
            }
            None => {}
        }

        self
    }

    fn join(&self, other: &Self) -> Self {
        Self { is_sure: self.is_sure && other.is_sure, registers: self.registers.intersection(&other.registers).copied().collect() }
    }

    fn with(mut self, register: Option<Register>) -> Self {
        self.is_sure |= register.is_some();
        self.registers.extend(register);

        self
    }
}

pub fn before_each_block(owner: &Owner<'_>, start: &Constant) -> BTreeMap<BlockId, Filled> {
    let blocks = &owner.routine.own.routine.blocks;
    let mut before = BTreeMap::from([(0, Filled::default())]);
    let mut waiting = vec![0];
    while let Some(block) = waiting.pop() {
        let first = before[&block].clone();
        let last = blocks[block].steps.iter().fold(first.clone(), |filled, step| filled.after(owner, step));
        let on_error = Filled { is_sure: first.is_sure, registers: BTreeSet::new() };
        let mut next = match &blocks[block].end {
            End::Branch { condition, then, otherwise } => {
                [(*then, true), (*otherwise, false)].map(|(next, truth)| (next, last.clone().with(proven(owner, start, condition, truth)))).to_vec()
            }
            end => end.successors().into_iter().map(|next| (next, last.clone())).collect(),
        };
        next.extend(blocks[block].handler.into_iter().chain(blocks[block].abandon).map(|next| (next, on_error.clone())));
        for (next, filled) in next {
            let joined = before.get(&next).map_or_else(|| filled.clone(), |known| known.join(&filled));
            if before.get(&next) != Some(&joined) {
                before.insert(next, joined);
                waiting.push(next);
            }
        }
    }

    before
}

fn proven(owner: &Owner<'_>, start: &Constant, condition: &Operand, truth: bool) -> Option<Register> {
    let Operand::Register(register) = condition else { return None };
    let (_, step) = owner.routine.definition(*register)?;
    let is_loaded = |operand: &Operand| match operand {
        Operand::Register(register) => owner.routine.definition(*register).and_then(|(_, step)| owner.loaded(step)),
        _ => None,
    };
    let is_nothing = matches!(start, Constant::Null | Constant::Absent);
    match &step.instruction {
        Instruction::Compute(row, operands) => match (row.meaning, &operands[..]) {
            (Meaning::Not, [value]) => proven(owner, start, value, !truth),
            (Meaning::Truth | Meaning::Copy, [value]) => {
                let is_false = matches!(start, Constant::Null | Constant::Absent | Constant::Bool(false));

                is_loaded(value).filter(|_| truth && is_false).or_else(|| proven(owner, start, value, truth))
            }
            (Meaning::Same, [value, Operand::Constant(constant)] | [Operand::Constant(constant), value]) if constant == start => {
                is_loaded(value).filter(|_| !truth)
            }
            (Meaning::NotSame, [value, Operand::Constant(constant)] | [Operand::Constant(constant), value]) if constant == start => {
                is_loaded(value).filter(|_| truth)
            }
            (_, [value]) if Operator::of(row) == Some(Operator::IsNull) => is_loaded(value).filter(|_| !truth && is_nothing),
            _ => None,
        },
        Instruction::Load(_, row) if Mode::of(row) == Some(Mode::IsSet) => owner.loaded(step).filter(|_| truth && is_nothing),
        _ => None,
    }
}
