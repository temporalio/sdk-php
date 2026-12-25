use super::returned::{content, returned};
use twa_ir::effect::{Effect, Outcome, Throws};
use twa_ir::graph::{Constant, Name};
use twa_ir::value::{Atom, Content};

const PROMISE: &str = "React\\Promise\\PromiseInterface";
const SCOPE: &str = "Temporal\\Workflow\\CancellationScopeInterface";

pub(super) fn promised(value: Content) -> Outcome {
    Outcome::Later { class: PROMISE.into(), value }
}

pub(super) fn nothing() -> Effect {
    Effect::pure(Content::constant(Constant::Null))
}

pub(super) fn anything() -> Effect {
    Effect::pure(Content::any())
}

pub(super) fn instance(class: &str) -> Effect {
    Effect::pure(Content::instance(class.into()))
}

pub(super) fn later(callbacks: &[Content]) -> Effect {
    let is_callback = |content: &&Content| !matches!(content.single(), Some(Atom::Constant(Constant::Null)));

    Effect { result: promised(Content::any()), throws: Throws::Any, ..Effect::calling(Content::any(), callbacks.iter().filter(is_callback)) }
}

pub(super) fn scope(callbacks: &[Content]) -> Effect {
    Effect { result: Outcome::Later { class: SCOPE.into(), value: Content::any() }, ..later(callbacks) }
}

pub(super) fn sending(command: &str) -> Effect {
    Effect { sends: Some(command.into()), ..later(&[]) }
}

pub(super) fn answering(command: &str, declared: Option<&Content>) -> Effect {
    Effect { result: promised(returned(declared)), ..sending(command) }
}

pub(super) fn failing(class: Name) -> Effect {
    Effect { throws: Throws::Classes(vec![class]), returns: false, ..nothing() }
}

pub(super) fn is_true(operand: Option<&Content>) -> bool {
    matches!(operand.and_then(Content::single), Some(Atom::Constant(Constant::Bool(true))))
}

pub(super) fn declared(result: &str) -> Effect {
    Effect::pure(content(result))
}

pub(super) fn named(operand: Option<&Content>) -> Option<Name> {
    match operand.and_then(Content::single) {
        Some(Atom::Constant(Constant::Text(text))) => Some(String::from_utf8_lossy(text).into()),
        _ => None,
    }
}
