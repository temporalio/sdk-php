use crate::names::returned;
use crate::program::{Body, Program, text};
use crate::rows;
use twa_ir::graph::{Constant, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Parameter, Passing, Place};
use twa_ir::value::{Content, Kinds};

fn caught(callback: impl Fn(&mut Body<Nothing>) -> Operand, rest: Vec<Body<Nothing>>) -> Content {
    let mut run = Body::new("run", &[], &[]);
    let handler = run.block();
    let error = run.register();
    run.routine.blocks[handler].error = Some(error);
    run.routine.blocks[0].handler = Some(handler);
    run.start(0);
    let callback = callback(&mut run);
    run.compute(rows::each(), &[callback]);
    run.give(Operand::NULL);
    run.start(handler);
    run.give(Operand::Register(error));

    returned(&Program::new([run].into_iter().chain(rest).collect()))
}

fn closure(body: &mut Body<Nothing>) -> Operand {
    body.emit(Instruction::New(Creation::Closure { function: FunctionId(1), captures: vec![] }))
}

fn failing() -> Body<Nothing> {
    let mut body = Body::new("failing", &[], &[]);
    body.end(End::Throw(text("error")));

    body
}

#[test]
fn error_of_a_callback_goes_out_of_the_row() {
    assert!(caught(closure, vec![failing()]).has(&Constant::text("error")));
}

#[test]
fn error_of_a_default_goes_out_of_the_row() {
    let mut callback = Body::new("callback", &["value"], &[]);
    callback.routine.parameters.push(Parameter { slot: 0, passing: Passing::Value, is_variadic: false, default: Some(FunctionId(2)) });

    assert!(caught(closure, vec![callback, failing()]).has(&Constant::text("error")));
}

#[test]
fn error_of_a_coroutine_goes_out_of_the_row() {
    let mut coroutine = failing();
    coroutine.routine.is_coroutine = true;

    assert!(caught(|run| run.call(Operand::Function(FunctionId(1)), &[]), vec![coroutine]).has(&Constant::text("error")));
}

#[test]
fn error_of_a_write_into_a_number_goes_to_the_handler() {
    let write = |run: &mut Body<Nothing>| {
        run.store(Place::value(Operand::int(5)).with(Link::Append), text("paid"));

        Operand::NULL
    };

    assert!(caught(write, vec![failing()]).kinds().has(Kinds::OBJECT));
}

#[test]
fn error_of_a_new_property_of_a_coroutine_goes_to_the_handler() {
    let write = |run: &mut Body<Nothing>| {
        let coroutine = run.call(Operand::Function(FunctionId(1)), &[]);
        run.store(Place::value(coroutine).with(Link::Field(text("status"))), text("paid"));

        Operand::NULL
    };
    let mut coroutine = Body::new("coroutine", &[], &[]);
    coroutine.routine.is_coroutine = true;
    coroutine.give(Operand::NULL);

    assert!(caught(write, vec![coroutine]).kinds().has(Kinds::OBJECT));
}
