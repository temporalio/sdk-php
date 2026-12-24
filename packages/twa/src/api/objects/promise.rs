use super::{Receiver, unsupported_method};
use crate::api::Call;
use crate::ast::Node;
use crate::compiler::{Compiler, NULL, caught_class, takes_each_error, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types, argument, item_callback};
use crate::{api, tla};
use std::rc::Rc;

pub fn result(types: &Types, call: &Call, receiver: &Receiver, environment: &Rc<Environment>) -> Result<Type> {
    let &Call { name, arguments, .. } = call;
    let &Receiver { holder, .. } = receiver;
    Ok(match (holder.kind, name) {
        (Kind::Promise, "cancel") => api::promises::cancel_type(),
        (Kind::Scope, "isDetached") => api::scopes::is_detached_type(),
        (Kind::Scope, "onCancel") => api::scopes::on_cancel_type(holder),
        _ => match name {
            "cancel" => Kind::Null.into(),
            "isCancelled" if holder.kind == Kind::Scope => Kind::Bool.into(),
            "then" | "catch" | "otherwise" | "finally" | "always" => {
                let mut handled = vec![];
                for (index, argument) in arguments.iter().enumerate() {
                    for closure in &types.of(&argument.value, environment)?.closures {
                        let is_success = name == "then" && index == 0 && closure.function.parameters.len() == 1;
                        let returned = match &argument.value.node {
                            Node::Closure(function) if is_success => types.returned(&item_callback(function, holder.element_or_mixed(), environment))?,
                            _ => types.returned(closure)?,
                        };
                        handled.push(if returned.is(&[Kind::Promise, Kind::Scope]) { returned.element_or_mixed() } else { returned });
                    }
                }
                let replaces = name == "then" && arguments.first().is_some_and(|argument| !matches!(argument.value.node, Node::Null));
                let kept = if replaces { Kind::Never.into() } else { holder.element_or_mixed() };
                let handled = if matches!(name, "finally" | "always") { vec![] } else { handled };
                Type::promise(handled.into_iter().fold(kept, Type::join))
            }
            _ => return unsupported_method(call, receiver),
        },
    })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, holder } = receiver;
    match (holder.kind, name) {
        (_, "then" | "catch" | "otherwise" | "finally" | "always") => callbacks(compiler, call, receiver, kind, frame),
        (Kind::Promise, "cancel") => api::promises::cancel(compiler, owner, holder, frame, at),
        (Kind::Scope, "isDetached") => api::scopes::is_detached(compiler, owner, frame),
        (Kind::Scope, "onCancel") => api::scopes::on_cancel(compiler, owner, arguments, frame, at),
        (Kind::Scope, "isCancelled") => {
            let scope = compiler.expression(owner, frame)?;
            Ok(format!("{}.scopes[{scope}.scope].cancelled", compiler.state()))
        }
        (Kind::Scope, "cancel") => {
            let scope = compiler.expression(owner, frame)?;
            let reason = argument(arguments, 0, "reason").map_or_else(|| Ok(NULL.into()), |reason| compiler.expression(reason, frame))?;
            compiler.call("cancel", vec![("scope", format!("{scope}.scope")), ("reason", reason)], frame, at)
        }
        _ => unsupported_method(call, receiver),
    }
}

fn callbacks(compiler: &mut Compiler, call: &Call, receiver: &Receiver, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, holder } = receiver;
    let promise = compiler.expression(owner, frame)?;
    let promise = compiler.promise(promise, holder);
    let keeps = matches!(name, "finally" | "always");
    let mut success = NULL.into();
    let mut failure = NULL.into();
    let mut classes = None;
    if arguments.is_empty() || arguments.len() > if name == "then" { 2 } else { 1 } {
        return unsupported(at, "promise callback arguments");
    }
    for (index, argument) in arguments.iter().enumerate() {
        if name == "then" && matches!(argument.value.node, Node::Null) {
            continue;
        }
        let Some(closure) = compiler.types.of(&argument.value, &frame.environment)?.closure().cloned() else {
            return unsupported(at, "promise callback");
        };
        let function = &closure.function;
        let rejected = matches!(name, "catch" | "otherwise") || index == 1;
        if matches!(name, "catch" | "otherwise")
            && let Some(class) = function.parameters.first().and_then(caught_class)
        {
            classes = Some(compiler.subclasses(class));
        }
        if function.is_generator()
            || function.parameters.len() > usize::from(!keeps)
            || function.parameters.iter().any(|p| p.by_reference || p.variadic || rejected && classes.is_none() && !takes_each_error(p))
            || compiler.types.returned(&closure)?.kind == Kind::Generator
        {
            return unsupported(at, "promise callback");
        }
        let (callback, runs) = compiler.promise_callback(&argument.value, function, &holder.element_or_mixed(), rejected, frame)?;
        if keeps && runs {
            success = callback.clone();
            failure = callback;
        } else if rejected {
            failure = callback;
        } else if !keeps {
            success = callback;
        }
    }
    let mut operation = vec![("promise", promise), ("success", success), ("failure", failure), ("keeps", tla::boolean(keeps).into())];
    operation.extend(classes.map(|classes| ("classes", classes)));
    compiler.call("then", operation, frame, at)
}
