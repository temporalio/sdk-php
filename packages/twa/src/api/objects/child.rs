use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::compiler::{Compiler, NULL, OPAQUE};
use crate::error::Result;
use crate::operation_names::SOME_OPERATION;
use crate::routine::Frame;
use crate::types::{ENCODED_VALUES, Environment, Kind, Type, Types, argument, operation};
use crate::{api, misuse, tla};
use std::rc::Rc;

pub fn result(types: &Types, call: &Call, receiver: &Receiver, environment: &Rc<Environment>) -> Result<Type> {
    let &Call { name, arguments, .. } = call;
    let &Receiver { owner, holder } = receiver;
    Ok(match &holder.class {
        None => match (name, &holder.options.workflow) {
            ("execute", Some(workflow)) => types.child_result(workflow, owner, arguments, 1, environment)?,
            ("getResult", Some(workflow)) => types.child_result(workflow, owner, arguments, 0, environment)?,
            ("start", Some(_)) | ("getExecution", _) => Type::promise(api::stubs::child_execution(holder)),
            ("getChildWorkflowType", Some(_)) => Kind::String.into(),
            ("getOptions", _) => api::stubs::options_of(holder.kind),
            ("signal", _) => Type::promise(Type::opaque(ENCODED_VALUES)),
            _ => return unsupported_method(call, receiver),
        },
        Some(class) => {
            let workflow = types.project.workflow(class)?;
            if workflow.handler == name {
                operation(&workflow.name, types.refined(&workflow.name, workflow.result.as_ref())?)
            } else {
                Type::promise(Type::opaque(ENCODED_VALUES))
            }
        }
    })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Receiver { holder, .. } = receiver;
    match &holder.class {
        None => untyped(compiler, call, receiver, kind, frame),
        Some(class) => typed(compiler, class, call, receiver, kind, frame),
    }
}

fn untyped(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, holder } = receiver;
    let stub = format!("{}.object", compiler.expression(owner, frame)?);
    let workflow = holder.options.workflow.clone().unwrap_or_default();
    match name {
        "signal" => {
            let signal = compiler.operation_name(arguments, "name", frame, at)?;
            let payload = compiler.array_payload(argument(arguments, 1, "args"), frame)?;
            let payload = compiler.kept_payload(&signal, payload, frame, at)?;
            compiler.for_each_name(&signal, frame, at, &mut |compiler, signal| {
                compiler.leaves_out_the_name(signal, "signal", at);
                compiler.signal_child(stub.clone(), signal, payload.clone(), NULL.into(), frame, at)
            })
        }
        "getExecution" => Ok(format!("[promise |-> {}.heap[{stub}].execution]", compiler.state())),
        "getChildWorkflowType" if workflow == SOME_OPERATION => Ok(compiler.child_type(&stub)),
        "getChildWorkflowType" => Ok(tla::string(&workflow)),
        "getOptions" => Ok(OPAQUE.into()),
        "getResult" => {
            for name in compiler.child_names(&workflow, owner, frame) {
                compiler.record_results(&name, kind, at)?;
            }
            compiler.throwable("TypeError")?;
            compiler.types.learn_message("TypeError");
            compiler.call("childResult", vec![("stub", stub)], frame, at)
        }
        "start" => {
            let payload = compiler.payload(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
            let name = compiler.child_name(&stub, &workflow, owner, frame, at)?;
            let payload = compiler.kept_payload(&name, payload, frame, at)?;
            compiler.for_each_name(&name, frame, at, &mut |compiler, name| {
                let operation = vec![("args", payload.clone()), ("stub", stub.clone()), ("result", "FALSE".into())];
                compiler.start_child(name, operation, holder.options.clone(), frame, at)
            })
        }
        _ => {
            let payload = compiler.array_payload(argument(arguments, 0, "args"), frame)?;
            let name = compiler.child_name(&stub, &workflow, owner, frame, at)?;
            let payload = compiler.kept_payload(&name, payload, frame, at)?;
            compiler.for_each_name(&name, frame, at, &mut |compiler, name| {
                compiler.record_results(name, kind, at)?;
                let operation = vec![("args", payload.clone()), ("stub", stub.clone()), ("result", "TRUE".into())];
                compiler.start_child(name, operation, holder.options.clone(), frame, at)
            })
        }
    }
}

fn typed(compiler: &mut Compiler, class: &str, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, holder } = receiver;
    let stub = format!("{}.object", compiler.expression(owner, frame)?);
    let workflow = compiler.project.workflow(class)?;
    let signal = workflow.signals.iter().find(|(_, method)| method == name);
    let unstarted = misuse::absent_workflow_method(class, name);
    let started = misuse::absent_child_signal(class, name, &workflow);
    if workflow.handler != name && signal.is_none() {
        compiler.values(arguments, frame)?;
        let is_unstarted = format!("{}.heap[{stub}].id = 0", compiler.state());
        return compiler.choose(
            &is_unstarted,
            &mut |compiler| compiler.misuse(misuse::BAD_METHOD_CALL, &unstarted, frame, at),
            &mut |compiler| compiler.misuse(misuse::BAD_METHOD_CALL, &started, frame, at),
            frame,
            at,
        );
    }
    let Some(payload) = compiler.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
    if let Some((signal, _)) = signal.filter(|_| workflow.handler != name) {
        let missing = compiler.bad_call_message(&unstarted, at)?;
        return compiler.signal_child(stub, signal, payload, missing, frame, at);
    }
    compiler.record_results(&workflow.name, kind, at)?;
    let again = compiler.bad_call_message(&started, at)?;
    let operation = vec![("args", payload), ("stub", stub), ("result", "TRUE".into()), ("again", again)];
    compiler.start_child(&workflow.name, operation, holder.options.clone(), frame, at)
}
