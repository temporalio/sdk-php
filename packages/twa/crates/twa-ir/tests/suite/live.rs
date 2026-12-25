use crate::program::Body;
use crate::rows;
use twa_ir::engine::Flow;
use twa_ir::graph::{End, FunctionId, Instruction, Nothing, Operand, Place};

fn is_live_in_the_loop(is_cell: bool) -> bool {
    let mut body = Body::<Nothing>::new("run", &["error"], &[]);
    let turn = body.block();
    body.end(End::Jump(turn));
    body.start(turn);
    if is_cell {
        body.emit(Instruction::Refer(Place::slot(0)));
    }
    let new = body.compute(rows::clock(), &[]);
    body.store(Place::slot(0), new);
    let test = body.compute(rows::is_set(), &[Operand::Slot(0)]);
    body.end(End::Branch { condition: test, then: turn, otherwise: turn });

    Flow::new(FunctionId(0), body.routine.into()).live.has_slot(turn, 0)
}

#[test]
fn slot_is_dead_before_a_write() {
    assert!(!is_live_in_the_loop(false));
}

#[test]
fn slot_that_is_a_cell_is_live_before_a_write() {
    assert!(is_live_in_the_loop(true));
}

fn is_error_live_before(end: impl Fn(usize) -> End) -> bool {
    let mut body = Body::<Nothing>::new("run", &[], &[]);
    let (handler, other) = (body.block(), body.block());
    let error = body.register();
    body.routine.blocks[0].handler = Some(handler);
    body.routine.blocks[handler].error = Some(error);
    body.end(end(handler));
    body.start(handler);
    body.give(Operand::Register(error));
    body.start(other);
    body.give(Operand::NULL);

    Flow::new(FunctionId(0), body.routine.into()).live.has_register(0, error)
}

#[test]
fn error_gives_a_new_value_to_its_register() {
    assert!(!is_error_live_before(|_| End::Return(Operand::NULL)));
}

#[test]
fn jump_to_a_handler_keeps_the_register_of_the_error() {
    assert!(is_error_live_before(End::Jump));
}
