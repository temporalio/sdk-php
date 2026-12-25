use super::own;
use crate::table::Table;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Instruction, Nothing, Operand, Register, Routine};

pub(super) struct Open<'a> {
    table: &'a dyn Table,
    made: BTreeMap<Register, Vec<&'a Instruction<Nothing>>>,
}

impl<'a> Open<'a> {
    pub fn new(routine: &'a Routine<Nothing>, table: &'a dyn Table) -> Self {
        let mut made: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for step in routine.blocks.iter().flat_map(|block| &block.steps) {
            if let Some(into) = step.into {
                made.entry(into).or_default().push(&step.instruction);
            }
        }

        Self { table, made }
    }

    pub fn has(&self, operand: &Operand) -> bool {
        self.can_be(operand, &mut BTreeSet::new())
    }

    fn can_be(&self, operand: &Operand, seen: &mut BTreeSet<Register>) -> bool {
        match operand {
            Operand::Constant(_) | Operand::Function(_) => false,
            Operand::Slot(_) => true,
            Operand::Register(register) if !seen.insert(*register) => false,
            Operand::Register(register) => self.made.get(register).is_none_or(|made| made.iter().any(|instruction| self.can_make(instruction, seen))),
        }
    }

    fn can_make(&self, instruction: &Instruction<Nothing>, seen: &mut BTreeSet<Register>) -> bool {
        match instruction {
            Instruction::Compute(row, operands) => {
                if [own::IS, own::HAS_CLASS, own::OVER, own::UNKNOWN].contains(&&*row.name) {
                    return false;
                }
                if *row.name == *own::MAY_RAISE {
                    return true;
                }
                let is_known = own::is_own(row) || self.table.text(row).is_some();

                !is_known || operands.iter().any(|operand| self.can_be(operand, seen))
            }
            Instruction::New(_) => false,
            _ => true,
        }
    }
}
