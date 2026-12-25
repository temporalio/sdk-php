use crate::program::{Body, Program};
use crate::rows;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Instruction, Nothing, Operand, Reach};
use twa_ir::questions::{Caller, Ways};
use twa_ir::values::{Bound, Engine, Entry};

const FIRST: FunctionId = FunctionId(0);
const SECOND: FunctionId = FunctionId(1);

fn bound(bodies: Vec<Body<Nothing>>) -> Bound {
    let program = Program::new(bodies);

    Engine::new(&program, &[program.entry()]).bound()
}

fn given() -> Body<Nothing> {
    Body::new("given", &[], &[])
}

#[test]
fn a_call_is_a_way() {
    let mut run = Body::new("run", &[], &[]);
    run.emit(Instruction::Call(Operand::Function(SECOND), vec![]));
    let ways = Ways::new(&bound(vec![run, given()]), &[FIRST], |_, _| false);

    assert_eq!(ways.to(ContextId(0)), Some(vec![]));
    assert_eq!(ways.to(ContextId(1)), Some(vec![Caller { context: ContextId(0), line: 1, unknown: None }]));
}

#[test]
fn a_hidden_call_is_no_way() {
    let mut run = Body::new("run", &[], &[]);
    run.emit(Instruction::Call(Operand::Function(SECOND), vec![]));
    let ways = Ways::new(&bound(vec![run, given()]), &[FIRST], |_, _| true);

    assert_eq!(ways.to(ContextId(1)), None);
}

#[test]
fn unknown_code_that_gets_a_closure_is_a_possible_way() {
    let mut run = Body::new("run", &[], &[]);
    let closure = run.emit(Instruction::New(Creation::Closure { function: SECOND, captures: vec![] }));
    run.emit(Instruction::Unknown { kind: "Call".into(), reason: "the function sort".into(), reach: Reach::Values(vec![closure]) });
    let ways = Ways::new(&bound(vec![run, given()]), &[FIRST], |_, _| false);

    assert_eq!(ways.to(ContextId(1)), Some(vec![Caller { context: ContextId(0), line: 2, unknown: Some("the function sort".into()) }]));
}

#[test]
fn a_call_is_a_better_way_than_unknown_code() {
    let mut run = Body::new("run", &[], &[]);
    run.emit(Instruction::Unknown { kind: "Call".into(), reason: "the function sort".into(), reach: Reach::Values(vec![Operand::Function(SECOND)]) });
    run.emit(Instruction::Call(Operand::Function(SECOND), vec![]));
    let ways = Ways::new(&bound(vec![run, given()]), &[FIRST], |_, _| false);

    assert_eq!(ways.to(ContextId(1)), Some(vec![Caller { context: ContextId(0), line: 2, unknown: None }]));
}

#[test]
fn a_callback_that_a_row_calls_is_a_way() {
    let mut run = Body::new("run", &[], &[]);
    let closure = run.emit(Instruction::New(Creation::Closure { function: SECOND, captures: vec![] }));
    run.compute(rows::sort(), &[Operand::NULL, closure]);
    let ways = Ways::new(&bound(vec![run, given()]), &[FIRST], |_, _| false);

    assert_eq!(ways.to(ContextId(1)), Some(vec![Caller { context: ContextId(0), line: 2, unknown: None }]));
}

#[test]
fn a_callback_that_a_row_only_gets_is_a_possible_way() {
    let mut run = Body::new("run", &[], &[]);
    let closure = run.emit(Instruction::New(Creation::Closure { function: SECOND, captures: vec![] }));
    run.compute(rows::sort(), &[closure, Operand::NULL]);
    let ways = Ways::new(&bound(vec![run, given()]), &[FIRST], |_, _| false);

    assert_eq!(ways.to(ContextId(1)), Some(vec![Caller { context: ContextId(0), line: 2, unknown: Some("code that is not known".into()) }]));
}

#[test]
fn an_entry_that_is_not_asked_for_has_no_way() {
    let program = Program::new(vec![given(), given()]);
    let bound = Engine::new(&program, &[program.entry(), Entry { function: SECOND, receiver: None, arguments: vec![], is_apart: false }]).bound();
    let ways = Ways::new(&bound, &[FIRST], |_, _| false);

    assert_eq!(ways.to(ContextId(1)), None);
}

#[test]
fn a_start_with_no_caller_has_a_way_through_unknown_code() {
    let program = Program::new(vec![given(), given()]);
    let bound = Engine::new(&program, &[program.entry(), Entry { function: SECOND, receiver: None, arguments: vec![], is_apart: false }]).bound();
    let ways = Ways::new(&bound, &[FIRST], |_, _| false).with_lost(&bound, |_, _| false);

    assert_eq!(ways.to(ContextId(1)), Some(vec![Caller { context: ContextId(0), line: 0, unknown: Some("code that is not known".into()) }]));
}
