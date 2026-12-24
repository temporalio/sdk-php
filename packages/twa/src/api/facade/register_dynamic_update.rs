use super::{Method, Unit};
use crate::ast::{Argument, At};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{CONTEXT, Type};
use std::rc::Rc;

pub const REGISTER_DYNAMIC_UPDATE: Unit = Unit {
    method: Method {
        name: "registerDynamicUpdate",
        model: "The handler gets each update that has no handler of its name.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(result()),
    },
    translate: |compiler, call, _, frame| translate(compiler, call.arguments, frame, call.at),
};

pub fn result() -> Type {
    Type::opaque(CONTEXT)
}

pub fn translate(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    compiler.register("update", true, arguments, frame, at)
}
