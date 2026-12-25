use crate::program::{Body, Program};
use twa_ir::graph::{End, Nothing, Operand};
use twa_ir::questions::Exits;

fn found(body: Body<Nothing>) -> usize {
    Program::new(vec![body]).ask(Exits::default()).found.len()
}

#[test]
fn an_exit_of_the_source_is_found() {
    let mut run = Body::new("run", &[], &[]);
    run.routine.blocks[0].end = End::Exit(Operand::ABSENT);

    assert_eq!(found(run), 1);
}

#[test]
fn a_return_is_no_exit() {
    let mut run = Body::new("run", &[], &[]);
    run.give(Operand::NULL);

    assert_eq!(found(run), 0);
}
