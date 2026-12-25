use twa_ir::graph::{Instruction, Operand};
use twa_ir::values::{BoundRoutine, CallSite};

const SIDE_EFFECT: &str = "Temporal\\Workflow::sideEffect";

pub fn is_closure(own: &BoundRoutine, call: CallSite) -> bool {
    let steps = &own.routine.blocks[call.block].steps;
    let Some(result) = steps[call.step].into else { return false };

    steps[call.step..].iter().any(|step| match &step.instruction {
        Instruction::Compute(row, operands) => &*row.name == SIDE_EFFECT && operands.contains(&Operand::Register(result)),
        _ => false,
    })
}
