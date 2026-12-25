use super::global::Global;
use super::routine::Draft;
use crate::language::Mode;
use crate::late::{Base, Instruction, Place, Routine};
use twa_ir::graph::{End, FunctionId, Name, Operand};

pub(super) fn file(main: FunctionId, path: &Name, is_once: bool) -> Routine {
    let flag = || Place::from(Base::Global(Global::File(path.clone()).name()));
    let mut draft = Draft::default();
    let mut run = draft.block();
    if is_once {
        let (first, known) = (run, draft.block());
        run = draft.block();
        let condition = draft.emit(first, Instruction::Load(flag(), Mode::Quiet.row()));
        draft.end(first, End::Branch { condition, then: known, otherwise: run });
        draft.end(known, End::Return(Operand::bool(true)));
    }
    draft.run(run, Instruction::Store(flag(), Operand::bool(true)));
    let result = draft.emit(run, Instruction::Call(Operand::Function(main), vec![]));
    let (own, plain) = (draft.block(), draft.block());
    let condition = draft.emit(run, Instruction::Compute(Mode::Exists.row(), vec![result.clone()]));
    draft.end(run, End::Branch { condition, then: own, otherwise: plain });
    draft.end(own, End::Return(result));
    draft.end(plain, End::Return(Operand::int(1)));

    draft.routine(path, &[], vec![])
}
