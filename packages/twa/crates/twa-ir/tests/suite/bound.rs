use crate::program::{Body, Program, text};
use crate::rows;
use twa_ir::graph::{Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Parameter, Passing, Place};
use twa_ir::values::{Bound, BoundRoutine, CallSite, Engine};

fn bound(program: &Program) -> Bound {
    Engine::new(program, &[program.entry()]).bound()
}

fn names(bound: &Bound, routine: &BoundRoutine, step: usize) -> Vec<String> {
    let contexts = routine.calls.get(&CallSite { block: 0, step }).into_iter().flatten();

    contexts.map(|context| bound.routine(*context).routine.name.to_string()).collect()
}

#[test]
fn row_that_starts_a_closure_has_its_context() {
    let mut run = Body::new("run", &["status"], &[0]);
    let closure = run.emit(Instruction::New(Creation::Closure { function: FunctionId(1), captures: vec![] }));
    run.compute(rows::each(), &[closure]);
    let bound = bound(&Program::new(vec![run, Body::new("given", &[], &[])]));
    let run = bound.routines().next().unwrap();

    assert_eq!(run.calls.len(), 1);
    assert_eq!(names(&bound, run, 1), ["given"]);
}

#[test]
fn routine_of_a_default_is_not_a_target() {
    let mut run = Body::new("run", &[], &[]);
    run.call(Operand::Function(FunctionId(1)), &[]);
    let mut check = Body::<Nothing>::new("check", &["value"], &[]);
    check.routine.parameters.push(Parameter { slot: 0, passing: Passing::Value, is_variadic: false, default: Some(FunctionId(2)) });
    let value = check.load(Place::slot(0));
    check.give(value);
    let mut default = Body::new("default", &[], &[]);
    default.give(text("paid"));
    let bound = bound(&Program::new(vec![run, check, default]));
    let run = bound.routines().next().unwrap();

    assert_eq!(names(&bound, run, 0), ["check"]);
    assert_eq!(run.defaults.len(), 1);
}

fn first_block(program: &Program) -> String {
    bound(program).routines().next().unwrap().routine.blocks[0].to_string()
}

#[test]
fn branch_with_one_side_is_a_jump() {
    let mut run = Body::new("run", &[], &[]);
    let test = run.compute(rows::same(), &[text("paid"), text("paid")]);
    let (then, otherwise) = run.branch(test);
    run.start(then);
    run.give(Operand::NULL);
    run.start(otherwise);
    run.give(Operand::NULL);

    assert_eq!(first_block(&Program::new(vec![run])), "\n    1: r0 = constant true\n    0: jump b1\n");
}

#[test]
fn branch_with_an_unknown_test_stays() {
    let mut run = Body::new("run", &["status"], &[0]);
    let test = run.compute(rows::same(), &[Operand::Slot(0), text("paid")]);
    let (then, otherwise) = run.branch(test);
    run.start(then);
    run.give(Operand::NULL);
    run.start(otherwise);
    run.give(Operand::NULL);

    assert_eq!(first_block(&Program::new(vec![run])), "\n    1: r0 = same s0, \"paid\"\n    0: branch r0 b1 b2\n");
}

#[test]
fn block_ends_after_a_step_that_always_raises() {
    let mut run = Body::new("run", &[], &[]);
    run.call(Operand::Function(FunctionId(1)), &[]);
    run.compute(rows::same(), &[text("paid"), text("paid")]);
    run.give(Operand::NULL);
    let mut check = Body::<Nothing>::new("check", &["value"], &[0]);
    check.give(Operand::NULL);

    assert_eq!(first_block(&Program::new(vec![run, check])), "\n    1: r0 = call f1 ()\n    0: exit absent\n");
}

fn steps_that_raise(program: &Program) -> Vec<usize> {
    let bound = bound(program);
    let run = bound.routines().next().unwrap();

    run.raises.iter().map(|place| place.step).collect()
}

#[test]
fn step_raises_only_with_values_that_can_raise() {
    let mut run = Body::new("run", &["value"], &[0]);
    run.store(Place::value(text("paid")).with(Link::Field(text("status"))), text("paid"));
    run.compute(rows::strict(), &[text("paid")]);
    run.compute(rows::strict(), &[Operand::ABSENT]);
    let mut raising = Body::new("raising", &[], &[]);
    raising.compute(rows::strict(), &[text("paid")]);
    raising.give(Operand::NULL);

    assert_eq!(steps_that_raise(&Program::new(vec![run])), [0, 2]);
    assert_eq!(steps_that_raise(&Program::new(vec![raising])), Vec::<usize>::new());
}

#[test]
fn end_that_waits_can_raise() {
    let mut run = Body::new("run", &["value"], &[0]);
    let after = run.block();
    let result = run.register();
    run.end(End::Suspend { value: Operand::Slot(0), key: None, delegates: false, into: result, next: after });
    run.start(after);
    run.give(Operand::NULL);

    assert_eq!(steps_that_raise(&Program::new(vec![run])), [0]);
}
