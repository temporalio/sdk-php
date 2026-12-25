use crate::program::Body;
use twa_ir::graph::{End, Nothing, Operand};
use twa_ir::questions::goes_on;

fn body(end: End) -> Body<Nothing> {
    let mut run = Body::new("run", &[], &[]);
    let next = run.block();
    run.end(End::Jump(next));
    run.start(next);
    run.end(end);

    run
}

#[test]
fn a_block_before_a_return_goes_on() {
    assert!(goes_on(&body(End::Return(Operand::ABSENT)).routine, 0));
}

#[test]
fn a_block_before_a_loop_goes_on() {
    assert!(goes_on(&body(End::Jump(0)).routine, 0));
}

#[test]
fn a_block_before_the_end_of_the_process_does_not_go_on() {
    assert!(!goes_on(&body(End::Exit(Operand::ABSENT)).routine, 0));
}
