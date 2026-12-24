use crate::ast::{Argument, At};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{CONTEXT, Type};
use std::rc::Rc;

pub fn result() -> Type {
    Type::opaque(CONTEXT)
}

pub fn translate(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    compiler.register("signal", false, arguments, frame, at)
}
