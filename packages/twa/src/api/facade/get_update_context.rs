use super::{Method, Unit};
use crate::ast::{Argument, At};
use crate::compiler::{Compiler, NULL, OPAQUE};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use std::rc::Rc;

pub const GET_UPDATE_CONTEXT: Unit = Unit {
    method: Method {
        name: "getUpdateContext",
        model: "`null` in the workflow method and in a signal handler. In an update handler the ID of the update is a value that the model does not know.",
        sends: false,
        needs_yield: false,
        result: |types, _, environment| Ok(result(types, environment)),
    },
    translate: |compiler, call, _, frame| translate(compiler, call.arguments, frame, call.at),
};

pub fn result(types: &Types, environment: &Environment) -> Type {
    let context = Type::opaque("Temporal\\Workflow\\UpdateContext");
    match environment.input.borrow().as_ref().filter(|_| !types.in_condition.get()).map(|input| input.kind) {
        Some("update") => context,
        Some("scope") | None => context.or_null(),
        Some(_) => Kind::Null.into(),
    }
}

pub fn translate(compiler: &mut Compiler, _: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    if result(compiler.types, &frame.environment).kind == Kind::Null {
        return Ok(NULL.into());
    }
    compiler.assume_unknown("the result of Workflow::getUpdateContext()", at);

    Ok(OPAQUE.into())
}
