use super::body::Body;
use std::collections::BTreeSet;
use twa_ir::graph::{Constant, Instruction, Meaning, Nothing, Operand};

pub(super) fn claims<'a>(bodies: impl Iterator<Item = &'a Body>) -> BTreeSet<String> {
    let steps = bodies.flat_map(|body| &body.routine.blocks).flat_map(|block| &block.steps);

    steps.filter_map(|step| claim(&step.instruction)).collect()
}

fn claim(instruction: &Instruction<Nothing>) -> Option<String> {
    match instruction {
        Instruction::Compute(row, operands) if row.meaning == Meaning::Claim => match operands.last() {
            Some(Operand::Constant(Constant::Text(text))) => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        },
        _ => None,
    }
}
