use super::{Receiver, unsupported_method};
use crate::api::{Call, failures, getters};
use crate::ast::Node;
use crate::compiler::{Compiler, FAILURE, NULL, OPAQUE, call_parts};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, NEXUS_FAILURE, Type, Types};
use std::rc::Rc;

pub fn result(types: &Types, call: &Call, receiver: &Receiver, _: &Rc<Environment>) -> Result<Type> {
    let &Call { name, .. } = call;
    let &Receiver { holder, .. } = receiver;
    let class = &holder.class;

    Ok(match name {
        "getPrevious" => Type::from(Kind::Throwable).or_null(),
        "getMessage" => match class.as_deref() {
            None | Some("Throwable" | "Exception") => Type::opaque("string"),
            Some(class) if types.project.is_a(class, FAILURE)? || types.has_unknown_message(class)? => Type::opaque("string"),
            _ => Kind::String.into(),
        },
        "getCode" => Type::opaque("int"),
        _ if let Some(getter) = getters::find(name) => types.failure_getter(getter, class.as_deref()),
        "getEndpoint" | "getService" | "getOperation" | "getOperationToken" if class.as_deref() == Some(NEXUS_FAILURE) => Kind::String.into(),
        "addSuppressed" => Kind::Null.into(),
        _ => return unsupported_method(call, receiver),
    })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, holder } = receiver;
    match name {
        _ if let Some(getter) = getters::find(name) => getters::translate(compiler, getter, owner, holder, frame, at),
        _ if kind.is_opaque() => unknown_value(compiler, call, receiver, kind, frame),
        "getEndpoint" | "getService" | "getOperation" | "getOperationToken" => {
            let error = compiler.expression(owner, frame)?;
            let field = match name {
                "getEndpoint" => "endpoint",
                "getService" => "service",
                "getOperation" => "operation",
                _ => "operationToken",
            };
            Ok(format!("{error}.{field}"))
        }
        _ => {
            let values = compiler.operands(&call_parts(owner, arguments), frame)?;
            Ok(match name {
                "getMessage" => format!("{}.message", values[0]),
                "getPrevious" => {
                    failures::cause(compiler, owner, &values[0], frame)?;
                    format!("{}.previous", values[0])
                }
                _ => NULL.into(),
            })
        }
    }
}

fn unknown_value(compiler: &mut Compiler, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { name, .. } = call;
    let &Receiver { owner, .. } = receiver;
    if name == "getMessage"
        && let Node::Method { owner, name, .. } = &owner.node
        && name == "getPrevious"
    {
        let error = compiler.expression(owner, frame)?;
        let failures = compiler.subclasses(FAILURE);
        compiler.ask_getter("getMessage");
        return Ok(format!("CauseMessage({error}, {failures})"));
    }
    if name == "getMessage" {
        let error = compiler.expression(owner, frame)?;
        let failures = compiler.subclasses(FAILURE);
        return Ok(format!(r#"(LET error == {error} IN IF error.class \in {failures} THEN Opaque ELSE error.message)"#));
    }
    Ok(OPAQUE.into())
}
