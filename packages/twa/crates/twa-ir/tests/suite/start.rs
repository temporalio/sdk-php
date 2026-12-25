use crate::names::{Returned, returned};
use crate::program::{Body, Program, field, text};
use crate::rows;
use twa_ir::graph::{Base, Constant, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Place};
use twa_ir::value::{Atom, Content};

const STATUS: &str = "status";

fn status_after(constructor: impl Fn(&mut Body<Nothing>)) -> Content {
    let mut run = Body::new("run", &["order"], &[0]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    run.method(object.clone(), "A", FunctionId(1), &[Operand::Slot(0)]);
    let status = run.method(object, "A", FunctionId(2), &[]);
    run.give(status);
    let mut construct = Body::new("construct", &["this", "order"], &[1]);
    constructor(&mut construct);
    let mut status = Body::new("status", &["this"], &[]);
    let value = status.load(field(0, STATUS));
    status.give(value);
    let mut parent = Body::new("parent", &["this"], &[]);
    parent.store(field(0, STATUS), text("paid"));
    parent.give(Operand::NULL);

    returned(&Program::new(vec![run, construct, status, parent]))
}

fn write(body: &mut Body<Nothing>) {
    body.store(field(0, STATUS), text("paid"));
}

fn finish(body: &mut Body<Nothing>) {
    body.give(Operand::NULL);
}

fn paid() -> Content {
    Content::constant(Constant::text("paid"))
}

fn null_or_paid() -> Content {
    Content::atoms_of([Constant::Null, Constant::text("paid")].map(Atom::Constant))
}

#[test]
fn field_that_a_constructor_writes_has_no_start_value() {
    let content = status_after(|body| {
        write(body);
        finish(body);
    });

    assert_eq!(content, paid());
}

#[test]
fn field_that_a_parent_constructor_writes_has_no_start_value() {
    let content = status_after(|body| {
        body.method(Operand::Slot(0), "A", FunctionId(3), &[]);
        finish(body);
    });

    assert_eq!(content, paid());
}

#[test]
fn field_that_one_way_of_a_constructor_writes_keeps_the_start_value() {
    let content = status_after(|body| {
        let test = body.compute(rows::is_int(), &[Operand::Slot(1)]);
        let (then, otherwise) = body.branch(test);
        body.start(then);
        write(body);
        body.end(End::Jump(otherwise));
        body.start(otherwise);
        finish(body);
    });

    assert_eq!(content, null_or_paid());
}

#[test]
fn field_of_an_object_that_a_constructor_gives_away_first_keeps_the_start_value() {
    let content = status_after(|body| {
        body.compute(rows::unknown(), &[Operand::Slot(0)]);
        write(body);
        finish(body);
    });

    assert!(content.has(&Constant::Null));
}

#[test]
fn start_value_that_a_constructor_reads_is_known() {
    let content = status_after(|body| {
        let old = body.load(field(0, STATUS));
        write(body);
        body.store(field(0, STATUS), old);
        finish(body);
    });

    assert_eq!(content, null_or_paid());
}

#[test]
fn each_object_of_a_loop_has_no_start_value() {
    let mut run = Body::new("run", &["order"], &[0]);
    let turn = run.block();
    run.end(End::Jump(turn));
    run.start(turn);
    let global = || Place::from(Base::Global("last".into()));
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    run.store(Place::value(object.clone()).with(Link::Field(text(STATUS))), text("paid"));
    run.store(global(), object);
    run.compute(rows::random(), &[]);
    let last = run.load(global().with(Link::Field(text(STATUS))));
    let test = run.compute(rows::same(), &[last.clone(), Operand::Slot(0)]);
    let (done, again) = run.branch(test);
    run.start(again);
    run.end(End::Jump(turn));
    run.start(done);
    run.give(last);

    assert_eq!(returned(&Program::new(vec![run])), paid());
}

#[test]
fn field_that_the_first_of_two_ways_writes_keeps_the_start_value() {
    let content = status_after(|body| {
        let test = body.compute(rows::is_int(), &[Operand::Slot(1)]);
        let (then, otherwise) = body.branch(test);
        let after = body.block();
        body.start(then);
        write(body);
        body.end(End::Jump(after));
        body.start(otherwise);
        body.end(End::Jump(after));
        body.start(after);
        finish(body);
    });

    assert_eq!(content, null_or_paid());
}

fn shared() -> Place<Nothing> {
    Place::from(Base::Global("shared".into()))
}

fn seen_through_a_global(constructor: impl Fn(&mut Body<Nothing>)) -> Content {
    let mut run = Body::new("run", &["order"], &[0]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    run.method(object, "A", FunctionId(1), &[Operand::Slot(0)]);
    run.give(Operand::NULL);
    let mut construct = Body::new("construct", &["this", "order"], &[1]);
    constructor(&mut construct);
    let mut look = Body::new("look", &[], &[]);
    let object = look.load(shared());
    let test = look.compute(rows::is_set(), std::slice::from_ref(&object));
    let (then, otherwise) = look.branch(test);
    look.start(otherwise);
    look.give(text("none"));
    look.start(then);
    let status = look.load(Place::value(object).with(Link::Field(text(STATUS))));
    look.give(status);
    let program = Program::new(vec![run, construct, look]);

    program.ask(Returned::default()).0.remove(&FunctionId(2)).unwrap_or_default()
}

fn finish_after_a_look(body: &mut Body<Nothing>) {
    body.call(Operand::Function(FunctionId(2)), &[]);
    write(body);
    finish(body);
}

#[test]
fn start_value_that_a_different_routine_reads_is_known() {
    let content = seen_through_a_global(|body| {
        body.store(shared(), Operand::Slot(0));
        finish_after_a_look(body);
    });

    assert!(content.has(&Constant::Null));
}

#[test]
fn start_value_that_is_read_after_one_of_two_ways_is_known() {
    let content = seen_through_a_global(|body| {
        let test = body.compute(rows::is_int(), &[Operand::Slot(1)]);
        let (then, otherwise) = body.branch(test);
        let after = body.block();
        body.start(then);
        body.end(End::Jump(after));
        body.start(otherwise);
        let own = body.load(Place::slot(0));
        body.end(End::Jump(after));
        body.start(after);
        body.store(shared(), own);
        finish_after_a_look(body);
    });

    assert!(content.has(&Constant::Null));
}

#[test]
fn field_that_one_of_two_contexts_writes_keeps_the_start_value() {
    let mut run = Body::new("run", &[], &[]);
    let open = run.call(Operand::Function(FunctionId(1)), &[Operand::Function(FunctionId(2))]);
    run.call(Operand::Function(FunctionId(1)), &[Operand::Function(FunctionId(3))]);
    let status = run.load(Place::value(open).with(Link::Field(text(STATUS))));
    run.give(status);
    let mut make = Body::new("make", &["is_paid"], &[0]);
    let object = make.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    let test = make.call(Operand::Slot(0), &[]);
    let (then, otherwise) = make.branch(test);
    make.start(then);
    make.store(Place::value(object.clone()).with(Link::Field(text(STATUS))), text("paid"));
    make.end(End::Jump(otherwise));
    make.start(otherwise);
    make.give(object);
    let answer = |value: bool| {
        let mut body = Body::new("answer", &[], &[]);
        body.give(Operand::bool(value));

        body
    };

    assert_eq!(returned(&Program::new(vec![run, make, answer(false), answer(true)])), null_or_paid());
}

#[test]
fn start_value_that_is_read_through_an_argument_is_known() {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    let status = run.method(object.clone(), "A", FunctionId(1), &[object]);
    run.give(status);
    let mut construct = Body::new("construct", &["this", "other"], &[1]);
    let status = construct.load(field(1, STATUS));
    write(&mut construct);
    construct.give(status);

    assert!(returned(&Program::new(vec![run, construct])).has(&Constant::Null));
}

#[test]
fn start_value_that_an_abandoned_coroutine_reads_is_known() {
    let mut run = Body::new("run", &[], &[]);
    let status = |object: &Operand| Place::value(object.clone()).with(Link::Field(text(STATUS)));
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    let promise = run.compute(rows::activity(), &[]);
    let abandon = run.block();
    run.routine.blocks[0].abandon = Some(abandon);
    run.suspend(promise);
    run.store(status(&object), text("paid"));
    run.end(End::Jump(abandon));
    run.start(abandon);
    let seen = run.load(status(&object));
    run.give(seen);
    run.routine.is_coroutine = true;

    assert_eq!(returned(&Program::new(vec![run])), null_or_paid());
}

#[test]
fn field_that_a_coroutine_writes_later_keeps_the_start_value() {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(STATUS.into(), Operand::NULL)] }));
    run.method(object.clone(), "A", FunctionId(1), &[]);
    let status = run.method(object, "A", FunctionId(2), &[]);
    run.give(status);
    let mut later = Body::new("later", &["this"], &[]);
    write(&mut later);
    finish(&mut later);
    later.routine.is_coroutine = true;
    let mut status = Body::new("status", &["this"], &[]);
    let value = status.load(field(0, STATUS));
    status.give(value);

    assert_eq!(returned(&Program::new(vec![run, later, status])), null_or_paid());
}
