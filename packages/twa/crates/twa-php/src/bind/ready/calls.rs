use crate::late::{Callee, Instruction, Late, Passed, Place, Routine};
use std::collections::{HashMap, HashSet};
use twa_ir::graph::{Operand, Register, Step};

#[derive(Default)]
pub(super) struct Calls {
    pub callees: HashMap<Register, Callee>,
    pub places: HashMap<Register, Place>,
    pub callables: HashSet<Register>,
}

impl Calls {
    pub fn of(routine: &Routine) -> Self {
        let mut calls = Self::default();
        for Step { into, instruction, .. } in routine.blocks.iter().flat_map(|block| &block.steps) {
            match (instruction, into) {
                (Instruction::Late(Late::Prepare(callee)), Some(into)) => {
                    calls.callees.insert(*into, callee.clone());
                }
                (Instruction::Late(Late::Pass { passed: Passed::Place(place), .. }), Some(into)) => {
                    calls.places.insert(*into, place.clone());
                }
                (Instruction::Late(Late::Callable(Operand::Register(target))), _) => {
                    calls.callables.insert(*target);
                }
                _ => {}
            }
        }

        calls
    }

    pub fn callee(&self, target: &Operand) -> Option<&Callee> {
        match target {
            Operand::Register(target) => self.callees.get(target),
            Operand::Slot(_) | Operand::Constant(_) | Operand::Function(_) => None,
        }
    }
}
