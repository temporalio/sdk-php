use super::own::{self, CUT, GUESS};
use crate::sdk::{self, Method};
use twa_ir::graph::{Instruction, Nothing, Step};

pub(super) fn method(step: &Step<Nothing>) -> Option<&'static Method> {
    match &step.instruction {
        Instruction::Compute(row, _) => sdk::method(&row.name),
        _ => None,
    }
}

pub(super) fn ends_a_block(step: &Step<Nothing>) -> bool {
    own::is(step, GUESS) || own::is(step, CUT) || method(step).is_some_and(|method| method.form.is_operation())
}
