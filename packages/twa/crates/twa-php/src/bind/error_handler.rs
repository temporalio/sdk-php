use super::Steps;
use super::global::Global;
use crate::language::{Mode, Operator, Types};
use twa_ir::graph::{Instruction, Link, Operand};

pub(super) fn can_be_set(steps: &Steps<'_>) -> bool {
    let handler = steps.facts.place(&Global::ErrorHandler.place()).content;

    !Types::of(&handler).is_only(Types::NOTHING)
}

pub(super) fn changed(name: &str, arguments: &[Operand], steps: &mut Steps<'_>) -> Option<Operand> {
    let (current, saved) = (Global::ErrorHandler.place(), Global::SavedErrorHandlers.place());
    match (name, arguments) {
        ("set_error_handler", [handler, ..]) => {
            let old = steps.emit(Instruction::Load(current.clone(), Mode::Quiet.row()));
            let older = steps.emit(Instruction::Load(saved.clone(), Mode::Quiet.row()));
            let all = steps.operator(Operator::Array, vec![old.clone(), older]);
            steps.run(Instruction::Store(saved, all));
            steps.run(Instruction::Store(current, handler.clone()));

            Some(old)
        }
        ("restore_error_handler", _) => {
            let old = steps.emit(Instruction::Load(saved.clone().with(Link::Index(Operand::int(0))), Mode::Quiet.row()));
            let older = steps.emit(Instruction::Load(saved.clone().with(Link::Index(Operand::int(1))), Mode::Quiet.row()));
            steps.run(Instruction::Store(saved, older));
            steps.run(Instruction::Store(current, old));

            Some(Operand::Constant(twa_ir::graph::Constant::Bool(true)))
        }
        _ => None,
    }
}
