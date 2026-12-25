use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use std::rc::Rc;

pub fn result(_: &Types, call: &Call, _: &Receiver, _: &Rc<Environment>) -> Result<Type> {
    let &Call { name, .. } = call;
    Ok(if name == "promise" { Type::promise(Kind::Mixed) } else { Kind::Null.into() })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, .. } = receiver;
    match name {
        "promise" => Ok(format!("[promise |-> {}.deferred]", compiler.expression(owner, frame)?)),
        "resolve" if arguments.len() == 1 => {
            let value = compiler.types.of(&arguments[0].value, &frame.environment)?;
            if value.is_opaque() {
                return unsupported(at, "value that the model does not know in Deferred::resolve()");
            }
            if value.is(&[Kind::Promise, Kind::Scope]) {
                return unsupported(at, "promise in Deferred::resolve()");
            }
            let values = compiler.operands(&[owner, &arguments[0].value], frame)?;
            compiler.call("resolve", vec![("promise", format!("{}.deferred", values[0])), ("value", values[1].clone())], frame, at)
        }
        _ => unsupported_method(call, receiver),
    }
}
