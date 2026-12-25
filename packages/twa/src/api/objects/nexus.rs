use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::compiler::{Compiler, NULL};
use crate::error::Result;
use crate::misuse;
use crate::routine::Frame;
use crate::types::{Environment, Kind, OperationId, Type, Types, operation};
use std::rc::Rc;

pub fn result(types: &Types, call: &Call, receiver: &Receiver, environment: &Rc<Environment>) -> Result<Type> {
    let &Call { name, arguments, .. } = call;
    let &Receiver { holder, .. } = receiver;
    let class = &holder.class;
    let (operation_name, result) = match (class, name) {
        (Some(class), _) => {
            let Some((name, result)) = types.project.nexus_operation(class, name)? else {
                return Ok(Type::promise(Kind::Null));
            };
            let result = types.refined(&name, result.as_ref())?;
            (name, result)
        }
        (None, "execute" | "start") => {
            let result = types.declared_result(arguments, 2, environment)?;
            (result.class.clone().unwrap_or_default(), result.element_or_mixed())
        }
        _ => return unsupported_method(call, receiver),
    };
    let result = operation(&operation_name, result);

    Ok(if class.is_none() && name == "start" { Type::promise(Type { kind: Kind::NexusHandle, ..result }) } else { result })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { holder, .. } = receiver;
    match &holder.class {
        Some(class) => {
            let Some((operation, _)) = compiler.project.nexus_operation(class, name)? else {
                compiler.values(arguments, frame)?;
                return compiler.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_operation(class, name), frame, at);
            };
            let Some(payload) = compiler.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
            let mut options = holder.options.clone();
            if options.service == OperationId::Generated {
                options.service = OperationId::Explicit(compiler.project.nexus_service(at, class)?);
            }
            compiler.start_nexus(&operation, (payload, arguments.len()), options, kind, frame, at)
        }
        None => compiler.execute_nexus(arguments, holder.options.clone(), kind, frame, at),
    }
}
