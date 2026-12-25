use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::compiler::{CANCEL_EXTERNAL, Compiler, NULL, OPAQUE};
use crate::error::{CANNOT_CHECK, Error, Result};
use crate::routine::Frame;
use crate::types::{ENCODED_VALUES, EXECUTION, Environment, Type, Types, argument};
use crate::{misuse, tla};
use std::rc::Rc;

pub fn result(_: &Types, call: &Call, receiver: &Receiver, _: &Rc<Environment>) -> Result<Type> {
    let &Call { name, .. } = call;
    let &Receiver { holder, .. } = receiver;
    Ok(match &holder.class {
        Some(_) => Type::promise(Type::opaque(ENCODED_VALUES)),
        None if holder.options.workflow.is_some() => match name {
            "signal" | "cancel" => Type::promise(Type::opaque(ENCODED_VALUES)),
            "getExecution" => Type::opaque(EXECUTION),
            _ => return unsupported_method(call, receiver),
        },
        _ => return unsupported_method(call, receiver),
    })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Receiver { holder, .. } = receiver;
    match &holder.class {
        Some(class) => typed(compiler, class, call, receiver, kind, frame),
        None => untyped(compiler, call, receiver, kind, frame),
    }
}

fn typed(compiler: &mut Compiler, class: &str, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, .. } = receiver;
    let workflow = compiler.project.workflow(class)?;
    let Some((signal, _)) = workflow.signals.iter().find(|(_, method)| method == name) else {
        compiler.values(arguments, frame)?;
        return compiler.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_external_signal(class, name), frame, at);
    };
    let target = compiler.expression(owner, frame)?;
    let place = compiler.slot(frame, "stub");
    compiler.store(&place, &target, at)?;
    let Some(payload) = compiler.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
    compiler.reach_external("signalExternal", signal, vec![("workflow", compiler.load(&place)), ("name", tla::string(signal)), ("args", payload)], frame, at)
}

fn untyped(compiler: &mut Compiler, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, .. } = receiver;
    let target = compiler.expression(owner, frame)?;
    if name == "getExecution" {
        return Ok(OPAQUE.into());
    }
    let place = compiler.slot(frame, "stub");
    compiler.store(&place, &target, at)?;
    if name == "cancel" {
        compiler.values(arguments, frame)?;
        compiler.replay_errors.push(Error::refused(at, "Unsupported comparison of the cancel of an external workflow", &CANNOT_CHECK));
        return compiler.reach_external("cancelExternal", CANCEL_EXTERNAL, vec![("workflow", compiler.load(&place))], frame, at);
    }
    let signal = compiler.operation_name(arguments, "name", frame, at)?;
    let payload = compiler.array_payload(argument(arguments, 1, "args"), frame)?;
    let payload = compiler.kept_payload(&signal, payload, frame, at)?;
    compiler.for_each_name(&signal, frame, at, &mut |compiler, signal| {
        compiler.leaves_out_the_name(signal, "signal", at);
        let operation = vec![("workflow", compiler.load(&place)), ("name", tla::string(signal)), ("args", payload.clone())];
        compiler.reach_external("signalExternal", signal, operation, frame, at)
    })
}
