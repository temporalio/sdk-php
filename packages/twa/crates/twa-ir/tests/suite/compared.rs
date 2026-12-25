use crate::program::{Body, Program, field, text};
use crate::rows;
use twa_ir::graph::{Constant, Creation, End, FunctionId, Instruction, Key, LateForm, Link, Nothing, Operand, Parameter, Passing, Place, Reach, Site};
use twa_ir::value::Source;

const FIRST: FunctionId = FunctionId(0);
const SECOND: FunctionId = FunctionId(1);

fn compared(program: &Program, source: &Source) -> Vec<(Vec<Key>, Vec<Constant>)> {
    program.compared(source).into_iter().map(|(origin, constants)| (origin.path, constants.into_iter().collect())).collect()
}

fn texts(values: &[&str]) -> Vec<Constant> {
    values.iter().map(|value| Constant::text(value)).collect()
}

fn argument() -> Source {
    Source::Argument(FIRST, 0)
}

fn checker<Late: LateForm>(slots: &[&str], value: impl Fn(&mut Body<Late>) -> Operand, constant: Operand) -> Body<Late> {
    let parameters: Vec<_> = (0..slots.len()).filter(|slot| slots[*slot] != "this").collect();
    let mut body = Body::new("check", slots, &parameters);
    let value = value(&mut body);
    let result = body.compute(rows::same(), &[value, constant]);
    body.give(result);

    body
}

#[test]
fn constant_in_the_same_routine() {
    let program = Program::new(vec![checker(&["status", "other"], |body| body.load(Place::slot(0)), text("paid"))]);

    assert_eq!(compared(&program, &argument()), [(vec![], texts(&["paid"]))]);
    assert_eq!(compared(&program, &Source::Argument(FIRST, 1)), []);
}

#[test]
fn constant_after_unknown_code_gives_the_object_back() {
    let given_back = |run: &mut Body<Nothing>| {
        let status = run.load(Place::slot(0));
        let object = run.emit(Instruction::New(Creation::Object { class: "Order".into(), fields: vec![("status".into(), status)] }));
        let unknown = Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach: Reach::Values(vec![object]) };
        let same = run.emit(unknown);

        run.load(Place::value(same).with(Link::Field(text("status"))))
    };

    assert_eq!(compared(&Program::new(vec![checker(&["status"], given_back, text("paid"))]), &argument()), [(vec![], texts(&["paid"]))]);
}

#[test]
fn constant_in_a_private_method() {
    let mut run = Body::new("run", &["this", "status"], &[1]);
    let (this, status) = (run.load(Place::slot(0)), run.load(Place::slot(1)));
    run.method(this, "Flow", SECOND, &[status]);
    let program = Program::new(vec![run, checker(&["this", "value"], |body| body.load(Place::slot(1)), text("paid"))]);

    assert_eq!(compared(&program, &argument()), [(vec![], texts(&["paid"]))]);
}

#[test]
fn constant_after_a_property() {
    let mut run = Body::new("run", &["this", "status"], &[1]);
    let status = run.load(Place::slot(1));
    run.store(field(0, "status"), status);
    let this = run.load(Place::slot(0));
    run.method(this, "Flow", SECOND, &[]);
    let program = Program::new(vec![run, checker(&["this"], |body| body.load(field(0, "status")), text("paid"))]);

    assert_eq!(compared(&program, &argument()), [(vec![], texts(&["paid"]))]);
}

#[test]
fn constants_of_a_match() {
    let mut run = Body::new("run", &["status"], &[0]);
    for arm in ["paid", "open", "late"] {
        let status = run.load(Place::slot(0));
        let test = run.compute(rows::same(), &[status, text(arm)]);
        let (then, otherwise) = run.branch(test);
        run.start(then);
        run.give(text(arm));
        run.start(otherwise);
    }

    assert_eq!(compared(&Program::new(vec![run]), &argument()), [(vec![], texts(&["late", "open", "paid"]))]);
}

#[test]
fn constant_after_a_closure() {
    let mut run = Body::new("run", &["status"], &[0]);
    let status = run.load(Place::slot(0));
    let closure = run.emit(Instruction::New(Creation::Closure { function: SECOND, captures: vec![status] }));
    run.compute(rows::each(), &[closure]);
    let mut check = checker(&["captured"], |body| body.load(Place::slot(0)), text("paid"));
    check.routine.parameters.clear();
    check.routine.captures.push(Parameter { slot: 0, passing: Passing::Value, is_variadic: false, default: None });

    assert_eq!(compared(&Program::new(vec![run, check]), &argument()), [(vec![], texts(&["paid"]))]);
}

#[test]
fn constant_for_an_item_of_a_result() {
    let mut run = Body::new("run", &["result"], &[]);
    let promise = run.compute(rows::activity(), &[]);
    let result = run.suspend(promise);
    let state = run.compute(rows::item(), &[result, text("state")]);
    let test = run.compute(rows::same(), &[text("done"), state]);
    run.give(test);
    let source = Source::Step(Site { function: FIRST, block: 0, step: 0, part: 0 });

    assert_eq!(compared(&Program::new(vec![run]), &source), [(vec![Key::text("state")], texts(&["done"]))]);
}

#[test]
fn constant_that_two_ways_give() {
    let mut run = Body::new("run", &["status", "expected"], &[0]);
    let choice = run.compute(rows::random(), &[]);
    let choice = run.compute(rows::truth(), &[choice]);
    let (then, otherwise) = run.branch(choice);
    let after = run.block();
    for (block, constant) in [(then, "paid"), (otherwise, "open")] {
        run.start(block);
        run.store(Place::slot(1), text(constant));
        run.end(End::Jump(after));
    }
    run.start(after);
    let test = run.compute(rows::not_same(), &[Operand::Slot(0), Operand::Slot(1)]);
    run.give(test);

    assert_eq!(compared(&Program::new(vec![run]), &argument()), [(vec![], texts(&["open", "paid"]))]);
}

#[test]
fn border_of_an_order() {
    let mut run = Body::new("run", &["count"], &[0]);
    let test = run.compute(rows::less(), &[Operand::Slot(0), Operand::int(3)]);
    run.give(test);

    assert_eq!(compared(&Program::new(vec![run]), &argument()), [(vec![], vec![Constant::Int(2), Constant::Int(3)])]);
}

#[test]
fn constants_of_a_list() {
    let mut run = Body::new("run", &["status"], &[0]);
    let list = run.compute(rows::list(), &[text("paid"), text("open")]);
    let test = run.compute(rows::element_of(), &[Operand::Slot(0), list]);
    run.give(test);

    assert_eq!(compared(&Program::new(vec![run]), &argument()), [(vec![], texts(&["open", "paid"]))]);
}

fn status_through(end: fn(Operand) -> End) -> Program {
    let mut run = Body::new("run", &["this", "status"], &[1]);
    let handler = run.block();
    let error = run.register();
    run.routine.blocks[handler].error = Some(error);
    run.routine.blocks[0].handler = Some(handler);
    run.start(0);
    let (this, status) = (run.load(Place::slot(0)), run.load(Place::slot(1)));
    let result = run.method(this, "Flow", SECOND, &[status]);
    let test = run.compute(rows::same(), &[result, text("returned")]);
    run.give(test);
    run.start(handler);
    let test = run.compute(rows::same(), &[Operand::Register(error), text("raised")]);
    run.give(test);
    let mut other = Body::new("other", &["this", "value"], &[1]);
    let value = other.load(Place::slot(1));
    other.end(end(value));

    Program::new(vec![run, other])
}

#[test]
fn constant_after_a_result() {
    assert_eq!(compared(&status_through(End::Return), &argument()), [(vec![], texts(&["returned"]))]);
}

#[test]
fn constant_after_an_error() {
    assert_eq!(compared(&status_through(End::Throw), &argument()), [(vec![], texts(&["raised"]))]);
}

#[test]
fn constant_after_an_item_of_a_given_list() {
    let mut run = Body::new("run", &["this", "status"], &[1]);
    let (this, status) = (run.load(Place::slot(0)), run.load(Place::slot(1)));
    let list = run.compute(rows::list(), &[status]);
    run.method(this, "Flow", SECOND, &[list]);
    let check = checker(&["this", "list"], |body| body.compute(rows::item(), &[Operand::Slot(1), Operand::int(0)]), text("paid"));

    assert_eq!(compared(&Program::new(vec![run, check]), &argument()), [(vec![], texts(&["paid"]))]);
}
