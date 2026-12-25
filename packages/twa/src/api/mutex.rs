use crate::ast::{At, Expr};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use std::rc::Rc;

pub fn wait(compiler: &mut Compiler, mutex: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
    let condition = compiler.await_condition(mutex, frame)?;

    compiler.call("await", vec![("closures", tla::sequence([condition]))], frame, at)
}
