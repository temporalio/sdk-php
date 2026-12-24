use crate::ast::At;
use crate::error::{Action, Error};

pub const THROW_OR_RETURN: Action = Action::Do("Throw an ApplicationFailure to fail the workflow, or return to finish it");

pub fn refusal(at: &At) -> Error {
    Error::refused(at, "Unsupported exit, because it stops the worker process", &THROW_OR_RETURN)
}
