use crate::program::{Body, Program, field};
use crate::rows;
use std::collections::BTreeMap;
use twa_ir::graph::{Constant, End, FunctionId, Nothing, Operand, Place, Step};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Observer, Spot, View};

const SECOND: FunctionId = FunctionId(1);

#[derive(Default)]
pub struct Returned(pub BTreeMap<FunctionId, Content>);

impl Observer for Returned {
    fn step(&mut self, _: Spot, _: &Step<Nothing>, _: &dyn View) {}

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        if let End::Return(value) = end {
            self.0.entry(spot.site.function).or_default().join(&view.value(value).content, &mut vec![]);
        }
    }
}

pub fn returned(program: &Program) -> Content {
    program.ask(Returned::default()).0.remove(&FunctionId(0)).unwrap_or_default()
}

fn bool(value: bool) -> Content {
    Content::constant(Constant::Bool(value))
}

fn is_null(body: &mut Body<Nothing>, place: Place<Nothing>) -> Operand {
    let value = body.load(place);

    body.compute(rows::same(), &[value, Operand::NULL])
}

fn tested_two_times(place: fn() -> Place<Nothing>, between: impl Fn(&mut Body<Nothing>), rest: Vec<Body<Nothing>>) -> Content {
    let mut run = Body::new("run", &["this", "value"], &[1]);
    let first = is_null(&mut run, place());
    let (then, otherwise) = run.branch(first);
    run.start(then);
    run.give(Operand::bool(true));
    run.start(otherwise);
    between(&mut run);
    let second = is_null(&mut run, place());
    let (then, otherwise) = run.branch(second);
    run.start(then);
    run.give(Operand::bool(false));
    run.start(otherwise);
    run.give(Operand::bool(true));
    let mut bodies = vec![run];
    bodies.extend(rest);

    returned(&Program::new(bodies))
}

#[test]
fn second_test_of_a_variable_has_the_same_answer() {
    assert_eq!(tested_two_times(|| Place::slot(1), |_| {}, vec![]), bool(true));
}

#[test]
fn write_gives_a_new_name() {
    let write = |body: &mut Body<Nothing>| {
        let new = body.compute(rows::unknown(), &[]);
        body.store(Place::slot(1), new);
    };

    assert_eq!(tested_two_times(|| Place::slot(1), write, vec![]), Content::bool());
}

#[test]
fn second_test_of_a_property_has_the_same_answer() {
    assert_eq!(tested_two_times(|| field(0, "value"), |_| {}, vec![]), bool(true));
}

#[test]
fn write_to_a_different_property_keeps_the_answer() {
    let write = |body: &mut Body<Nothing>| {
        body.store(field(0, "other"), Operand::NULL);
    };

    assert_eq!(tested_two_times(|| field(0, "value"), write, vec![]), bool(true));
}

fn with_method(name: &str) -> Content {
    let mut method = Body::new("method", &["this"], &[]);
    method.store(field(0, name), Operand::NULL);
    let call = |body: &mut Body<Nothing>| {
        let this = body.load(Place::slot(0));
        body.method(this, "Flow", SECOND, &[]);
    };

    tested_two_times(|| field(0, "value"), call, vec![method])
}

#[test]
fn method_that_writes_the_property_removes_the_answer() {
    assert_eq!(with_method("value"), Content::bool());
}

#[test]
fn unknown_call_removes_the_answer() {
    let call = |body: &mut Body<Nothing>| {
        body.compute(rows::unknown(), &[]);
    };

    assert_eq!(tested_two_times(|| field(0, "value"), call, vec![]), Content::bool());
}

#[test]
fn wait_removes_the_answer_of_a_property_only() {
    let wait = |body: &mut Body<Nothing>| {
        let promise = body.compute(rows::activity(), &[]);
        body.suspend(promise);
    };

    assert_eq!(tested_two_times(|| field(0, "value"), wait, vec![]), Content::bool());
    assert_eq!(tested_two_times(|| Place::slot(1), wait, vec![]), bool(true));
}

#[test]
fn values_of_two_turns_are_different() {
    let mut run = Body::new("run", &["last"], &[]);
    let header = run.block();
    run.end(End::Jump(header));
    run.start(header);
    let new = run.compute(rows::random(), &[]);
    let test = run.compute(rows::same(), &[Operand::Slot(0), new.clone()]);
    run.store(Place::slot(0), new);
    let (then, _) = run.branch(test);
    run.routine.blocks[header].end = match run.routine.blocks[header].end.clone() {
        End::Branch { condition, then, .. } => End::Branch { condition, then, otherwise: header },
        end => end,
    };
    run.start(then);
    run.give(Operand::int(1));

    assert_eq!(returned(&Program::new(vec![run])), Content::constant(Constant::Int(1)));
}

#[test]
fn answer_stays_in_a_value_after_two_ways_meet() {
    let mut run = Body::new("run", &["value", "copy"], &[0]);
    let value = run.load(Place::slot(0));
    run.store(Place::slot(1), value.clone());
    let test = run.compute(rows::same(), &[value, Operand::text("paid")]);
    let (then, otherwise) = run.branch(test);
    let after = run.block();
    run.start(then);
    run.end(End::Jump(after));
    run.start(otherwise);
    run.store(Place::slot(1), Operand::text("open"));
    run.end(End::Jump(after));
    run.start(after);
    let copy = run.load(Place::slot(1));
    run.give(copy);

    assert_eq!(returned(&Program::new(vec![run])), Content::atoms_of([Constant::text("open"), Constant::text("paid")].map(Atom::Constant)));
}
