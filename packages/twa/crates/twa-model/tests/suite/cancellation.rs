use crate::checker::{Model, Size};
use crate::graph::{Body, Program, field, parameter, text};
use crate::php::{self, Php};
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Instruction, Link, Operand, Passing, Place};
use twa_model::export::{Entry, export};

const WORLD: &str = include_str!("../worlds/cancellation.tla");
const ACTIVITY_FAILURE: &str = "Temporal\\Exception\\Failure\\ActivityFailure";
const CANCELED_FAILURE: &str = "Temporal\\Exception\\Failure\\CanceledFailure";

fn greet() -> Body {
    const NAME: usize = 0;
    const RESULTS: usize = 1;
    const SCOPE: usize = 2;
    const VALUES: usize = 3;
    const PROMISE: usize = 4;
    const ERROR: usize = 5;
    const POSITION: usize = 6;
    const THIS: usize = 7;
    let mut body = Body::new("greet", &["name", "results", "scope", "values", "promise", "e", "#1", "this"]);
    body.routine.is_coroutine = true;
    body.routine.parameters = vec![parameter(NAME, Passing::Value)];
    let empty = body.compute("array", &[]);
    body.store(Place::slot(RESULTS), empty);
    let results = body.emit(Instruction::Refer(Place::slot(RESULTS)));
    let closure = body.closure(1, &[Operand::Slot(NAME), results, Operand::Slot(THIS)]);
    let scope = body.compute("Temporal\\Workflow::async", &[closure]);
    body.store(Place::slot(SCOPE), scope);
    let any = body.compute("Temporal\\Promise::any", &[Operand::Slot(RESULTS)]);
    let first = body.block();
    body.suspend(any, first);
    body.start(first);
    body.compute("Temporal\\Workflow\\CancellationScopeInterface::cancel", &[Operand::Slot(SCOPE), Operand::NULL]);
    let empty = body.compute("array", &[]);
    body.store(Place::slot(VALUES), empty);
    let (items, head, exit) = body.iterate(Operand::Slot(RESULTS), POSITION);
    let item = body.compute("item_at", &[items, Operand::Slot(POSITION)]);
    body.store(Place::slot(PROMISE), item);
    let catch = body.block();
    let wait = body.handled_block(catch);
    let after = body.handled_block(catch);
    body.jump(wait);
    body.start(wait);
    let value = body.suspend(Operand::Slot(PROMISE), after);
    body.start(after);
    body.store(Place::slot(VALUES).with(Link::Append), value);
    body.jump(head);
    let error = body.handler(catch);
    let (is_activity, other, rethrow) = (body.block(), body.block(), body.block());
    body.start(catch);
    let test = body.compute("is_a", &[error.clone(), text(ACTIVITY_FAILURE)]);
    body.branch(test, is_activity, other);
    body.start(is_activity);
    body.store(Place::slot(ERROR), error.clone());
    let previous = body.compute("Throwable::getPrevious", &[Operand::Slot(ERROR)]);
    let test = body.compute("is_a", &[previous, text(CANCELED_FAILURE)]);
    let test = body.compute("!", &[test]);
    body.branch(test, rethrow, head);
    body.start(other);
    body.end(End::Throw(error));
    body.start(rethrow);
    body.end(End::Throw(Operand::Slot(ERROR)));
    body.start(exit);
    body.end(End::Return(Operand::Slot(VALUES)));

    body
}

fn requests() -> Body {
    const NAME: usize = 0;
    const RESULTS: usize = 1;
    const THIS: usize = 2;
    const MESSAGE: usize = 3;
    const KEY: usize = 4;
    const POSITION: usize = 5;
    let mut body = Body::new("{closure:Temporal\\Samples\\CancellationScope\\GreetingWorkflow::greet():57}", &["name", "results", "this", "msg", "i", "#1"]);
    body.routine.captures = vec![parameter(NAME, Passing::Value), parameter(RESULTS, Passing::Cell), parameter(THIS, Passing::Value)];
    let messages = body.load(field(THIS, "messages"));
    let (items, head, exit) = body.iterate(messages, POSITION);
    let item = body.compute("item_at", &[items.clone(), Operand::Slot(POSITION)]);
    body.store(Place::slot(MESSAGE), item);
    let key = body.compute("key_at", &[items, Operand::Slot(POSITION)]);
    body.store(Place::slot(KEY), key);
    let arguments = body.compute("array", &[Operand::Slot(MESSAGE), Operand::Slot(NAME)]);
    let limit = body.compute("none", &[]);
    let name = text("CancellationScope.ComposeGreeting");
    let promise = body.compute("Temporal\\Workflow::executeActivity", &[name, arguments, Operand::bool(true), Operand::int(0), limit]);
    body.store(Place::slot(RESULTS).with(Link::Append), promise);
    body.jump(head);
    body.start(exit);
    body.end(End::Return(Operand::ABSENT));

    body
}

pub fn model(name: &str, batch: u32) -> Model {
    let program = Program::new([greet().routine, requests().routine], php::effect);
    let bound = program.engine("Flow", &[0]).bound();
    let arguments = vec!["[object |-> 1]".into(), "\"name\"".into()];
    let entry = Entry { kind: "workflow", condition: String::new(), context: ContextId(0), arguments };
    let world = WORLD.replace("BatchSize == 1", &format!("BatchSize == {batch}"));

    Model::new(name, &world, &export(&bound, &[entry], &Php))
}

#[test]
fn size_with_one_event() {
    assert_eq!(model("cancellation-one-event", 1).size(), Size { distinct: 15_161, generated: 46_669, depth: 8 });
}

#[test]
fn size_with_two_events() {
    assert_eq!(model("cancellation-two-events", 2).size(), Size { distinct: 31_733, generated: 259_993, depth: 6 });
}

#[test]
fn verdicts() {
    let model = model("cancellation-verdicts", 1);

    assert_eq!(model.verdict("BeforeTheBound"), "ok");
    assert_eq!(model.verdict("StandardCanFinish"), "invariant");
    assert_eq!(model.verdict("StandardFinishes"), "ok");
    assert_eq!(model.verdict("StandardStarts1"), "invariant");
    assert_eq!(model.verdict("StandardNoPhpError"), "ok");
    assert_eq!(model.verdict("StandardHandlersFinishAtTheEnd"), "ok");
}
