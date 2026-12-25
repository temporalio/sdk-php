use crate::checker::{Model, Size};
use crate::graph::{Body, Program, field, parameter, text};
use crate::php::{self, Php};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, End, Instruction, Link, Operand, Passing, Place};
use twa_model::export::{Entry, export};

const WORLD: &str = include_str!("../worlds/nexus.tla");
const CANCELED_FAILURE: &str = "Temporal\\Exception\\Failure\\CanceledFailure";
const OPERATION_FAILURE: &str = "Temporal\\Exception\\Failure\\NexusOperationFailure";
pub const UNKNOWN_FAILURE: &str =
    "([unknownKind |-> \"A CanceledFailure needs a Nexus handler that gives it\"] @@ Throwable(\"CanceledFailure\", Opaque, Null))";

fn hello() -> Body {
    const MESSAGE: usize = 0;
    const PROMISES: usize = 1;
    const SCOPE: usize = 2;
    const FIRST: usize = 3;
    const PROMISE: usize = 4;
    const ERROR: usize = 5;
    const POSITION: usize = 6;
    const THIS: usize = 7;
    let mut body = Body::new("hello", &["message", "promises", "scope", "first", "promise", "e", "#1", "this"]);
    body.routine.is_coroutine = true;
    body.routine.parameters = vec![parameter(MESSAGE, Passing::Value)];
    let empty = body.compute("array", &[]);
    body.store(Place::slot(PROMISES), empty);
    let promises = body.emit(Instruction::Refer(Place::slot(PROMISES)));
    let closure = body.closure(1, &[Operand::Slot(MESSAGE), promises, Operand::Slot(THIS)]);
    let scope = body.compute("Temporal\\Workflow::async", &[closure]);
    body.store(Place::slot(SCOPE), scope);
    let any = body.compute("Temporal\\Promise::any", &[Operand::Slot(PROMISES)]);
    let after = body.block();
    let first = body.suspend(any, after);
    body.start(after);
    body.store(Place::slot(FIRST), first);
    body.compute("Temporal\\Workflow\\CancellationScopeInterface::cancel", &[Operand::Slot(SCOPE), Operand::NULL]);
    let (items, head, exit) = body.iterate(Operand::Slot(PROMISES), POSITION);
    let item = body.compute("item_at", &[items, Operand::Slot(POSITION)]);
    body.store(Place::slot(PROMISE), item);
    let catch = body.block();
    let wait = body.handled_block(catch);
    let after = body.handled_block(catch);
    body.jump(wait);
    body.start(wait);
    body.suspend(Operand::Slot(PROMISE), after);
    body.start(after);
    body.jump(head);
    let error = body.handler(catch);
    let (other, is_operation, rethrow, unknown) = (body.block(), body.block(), body.block(), body.block());
    body.start(catch);
    let test = body.compute("is_a", &[error.clone(), text(CANCELED_FAILURE)]);
    body.branch(test, head, other);
    body.start(other);
    let test = body.compute("is_a", &[error.clone(), text(OPERATION_FAILURE)]);
    body.branch(test, is_operation, unknown);
    body.start(is_operation);
    body.store(Place::slot(ERROR), error.clone());
    let previous = body.compute("Throwable::getPrevious", &[Operand::Slot(ERROR)]);
    let test = body.compute("is_a", &[previous, text(CANCELED_FAILURE)]);
    let test = body.compute("!", &[test]);
    body.branch(test, rethrow, head);
    body.start(unknown);
    body.end(End::Throw(error));
    body.start(rethrow);
    body.end(End::Throw(Operand::Slot(ERROR)));
    body.start(exit);
    let message = body.load(field(FIRST, "message"));
    body.end(End::Return(message));

    body
}

fn requests(languages: &[&str]) -> Body {
    const MESSAGE: usize = 0;
    const PROMISES: usize = 1;
    const LANGUAGE: usize = 2;
    const THIS: usize = 3;
    const POSITION: usize = 4;
    let mut body = Body::new("{closure:HelloCallerWorkflowImpl::hello():40}", &["message", "promises", "language", "this", "#1"]);
    body.routine.captures = vec![parameter(MESSAGE, Passing::Value), parameter(PROMISES, Passing::Cell), parameter(THIS, Passing::Value)];
    let cases: Vec<_> = languages.iter().map(|language| body.compute("map", &[text("name"), text(language), text("value"), text(language)])).collect();
    let cases = body.compute("array", &cases);
    let (items, head, exit) = body.iterate(cases, POSITION);
    let item = body.compute("item_at", &[items, Operand::Slot(POSITION)]);
    body.store(Place::slot(LANGUAGE), item);
    let fields = vec![("message".into(), Operand::Slot(MESSAGE)), ("language".into(), Operand::Slot(LANGUAGE))];
    let input = body.emit(Instruction::New(Creation::Object { class: "Temporal\\Samples\\Nexus\\Service\\HelloInput".into(), fields }));
    let arguments = body.compute("array", &[input]);
    let endpoint = text("my-cancellation-nexus-endpoint");
    let operands = [text("hello"), arguments, endpoint, text("SampleNexusService"), text("WaitRequested")];
    let promise = body.compute("Temporal\\Workflow::executeNexusOperation", &operands);
    body.store(Place::slot(PROMISES).with(Link::Append), promise);
    body.jump(head);
    body.start(exit);
    body.end(End::Return(Operand::ABSENT));

    body
}

pub fn model(name: &str, languages: &[&str], errors: &str) -> Model {
    let program = Program::new([hello().routine, requests(languages).routine], php::effect);
    let bound = program.engine("Flow", &[0]).bound();
    let arguments = vec!["[object |-> 1]".into(), "\"message\"".into()];
    let entry = Entry { kind: "workflow", condition: String::new(), context: ContextId(0), arguments };
    let world = WORLD.replace("@ERRORS@", errors);

    Model::new(name, &world, &export(&bound, &[entry], &Php))
}

#[test]
fn size_with_one_kind_of_error() {
    assert_eq!(model("nexus-2-1", &["EN", "FR"], "").size(), Size { distinct: 85, generated: 179, depth: 6 });
    assert_eq!(model("nexus-3-1", &["EN", "FR", "DE"], "").size(), Size { distinct: 1_493, generated: 3_781, depth: 8 });
}

#[test]
fn size_with_two_kinds_of_errors() {
    let errors = format!(", {UNKNOWN_FAILURE}");

    assert_eq!(model("nexus-2-2", &["EN", "FR"], &errors).size(), Size { distinct: 125, generated: 275, depth: 6 });
    assert_eq!(model("nexus-3-2", &["EN", "FR", "DE"], &errors).size(), Size { distinct: 2_713, generated: 6_885, depth: 8 });
}

#[test]
fn verdicts() {
    let model = model("nexus-verdicts", &["EN", "FR", "DE"], &format!(", {UNKNOWN_FAILURE}"));

    assert_eq!(model.verdict("BeforeTheBound"), "ok");
    assert_eq!(model.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(model.verdict("StandardCanFinish"), "invariant");
    assert_eq!(model.verdict("StandardFinishes"), "ok");
    assert_eq!(model.verdict("StandardStarts1"), "invariant");
    assert_eq!(model.verdict("StandardNoPhpError"), "ok");
    assert_eq!(model.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(model.verdict("StandardNoOpenOperationAtTheEnd"), "invariant");
}

#[test]
#[ignore = "477,505 states"]
fn size_with_five_languages() {
    let languages = ["EN", "FR", "DE", "ES", "TR"];

    assert_eq!(model("nexus-5-1", &languages, "").size(), Size { distinct: 477_505, generated: 1_596_667, depth: 12 });
}
