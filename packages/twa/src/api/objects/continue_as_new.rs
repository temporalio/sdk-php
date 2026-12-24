use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::compiler::{Compiler, NULL};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use crate::{misuse, tla};
use std::rc::Rc;

pub fn result(_: &Types, _: &Call, _: &Receiver, _: &Rc<Environment>) -> Result<Type> {
    Ok(Type::promise(Kind::Never))
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { holder, .. } = receiver;
    match &holder.class {
        Some(class) => {
            let workflow = compiler.project.workflow(class)?;
            if workflow.handler != name {
                compiler.values(arguments, frame)?;
                return compiler.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_workflow_method(class, name), frame, at);
            }
            let Some(payload) = compiler.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
            let name = workflow.name;
            compiler.call("continueAsNew", vec![("name", tla::string(&name)), ("args", payload)], frame, at)
        }
        _ => unsupported_method(call, receiver),
    }
}
