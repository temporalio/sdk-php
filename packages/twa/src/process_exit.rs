use crate::ast::At;
use crate::error::{Action, Error};

const ACTION: Action = Action::Do("Throw an ApplicationFailure to fail the workflow, or return to finish it");

pub fn refusal(at: &At) -> Error {
    Error::refused(at, "Unsupported exit, because it stops the worker process", &ACTION)
}

pub fn stopped() -> Error {
    Error::Project(format!("The worker process stops without an error, for example because the workflow code calls exit or die. {}", ACTION.text()))
}
