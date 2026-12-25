use crate::program::Body;
use crate::rows;
use twa_ir::graph::{Instruction, Nothing, Operand, Place, Reach};
use twa_ir::questions::is_unused;

const OWN: Operand = Operand::Slot(0);

fn stored() -> Body<Nothing> {
    let mut run = Body::new("run", &["own"], &[]);
    let value = run.compute(rows::activity(), &[]);
    run.store(Place::slot(0), value);

    run
}

#[test]
fn a_value_that_only_a_variable_keeps_is_not_used() {
    assert!(is_unused(&stored().routine, 0));
}

#[test]
fn a_returned_variable_uses_its_value() {
    let mut run = stored();
    run.give(OWN);

    assert!(!is_unused(&run.routine, 0));
}

#[test]
fn a_variable_with_a_reference_uses_its_value() {
    let mut run = stored();
    run.emit(Instruction::Refer(Place::slot(0)));

    assert!(!is_unused(&run.routine, 0));
}

#[test]
fn an_unknown_step_that_reads_each_variable_uses_the_value() {
    let mut run = stored();
    run.emit(Instruction::Unknown { kind: "Call".into(), reason: "extract".into(), reach: Reach::Frame });

    assert!(!is_unused(&run.routine, 0));
}
