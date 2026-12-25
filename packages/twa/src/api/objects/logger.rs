use super::Receiver;
use crate::api::Call;
use crate::compiler::{Compiler, NULL};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use std::rc::Rc;

pub fn result(_: &Types, _: &Call, _: &Receiver, _: &Rc<Environment>) -> Result<Type> {
    Ok(Kind::Null.into())
}

pub fn translate(compiler: &mut Compiler, call: &Call, _: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { arguments, .. } = call;
    compiler.operands(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
    Ok(NULL.into())
}
