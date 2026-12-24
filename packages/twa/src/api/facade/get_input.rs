use super::{Method, Unit};
use crate::ast::{Argument, At};
use crate::compiler::{Compiler, OPAQUE};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Type, Types};
use std::rc::Rc;

pub const GET_INPUT: Unit = Unit {
    method: Method {
        name: "getInput",
        model: "The arguments of the world.",
        sends: false,
        needs_yield: false,
        result: |types, _, environment| Ok(result(types, environment)),
    },
    translate: |compiler, call, _, frame| translate(compiler, call.arguments, frame, call.at),
};

pub fn result(types: &Types, environment: &Environment) -> Type {
    let input = environment.input.borrow().clone().filter(|_| !types.in_condition.get());

    Type::input(input.and_then(|input| input.values.clone()))
}

pub fn translate(compiler: &mut Compiler, _: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    if result(compiler.types, &frame.environment).values.is_none() {
        compiler.assume_unknown("the result of Workflow::getInput()", at);
    }

    Ok(OPAQUE.into())
}
