use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use std::rc::Rc;

pub fn result(_: &Types, call: &Call, receiver: &Receiver, _: &Rc<Environment>) -> Result<Type> {
    let &Call { name, .. } = call;
    let &Receiver { holder, .. } = receiver;
    Ok(match name {
        "getResult" => Type { kind: Kind::Promise, nullable: false, ..holder.clone() },
        "getOperationToken" => Type::from(Kind::String).or_null(),
        _ => return unsupported_method(call, receiver),
    })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, .. } = call;
    let &Receiver { owner, holder } = receiver;
    let mut handle = compiler.expression(owner, frame)?;
    if holder.nullable && !compiler.pure {
        let message = format!("Call to a member function {name}() on null");
        handle = compiler.check_value(&handle, |_, handle| format!("{handle} = Null"), &message, frame, at)?;
    }
    Ok(if name == "getResult" { format!("[promise |-> {handle}.promise]") } else { format!("{handle}.token") })
}
