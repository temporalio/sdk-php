use super::{Call, Method, Unit};
use crate::callable_value::facade_method;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type};
use std::rc::Rc;

pub const ASYNC: Unit = Unit {
    method: Method {
        name: "async",
        model: "Starts a coroutine in a new cancellation scope.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| {
            Ok(Type {
                class: types.returned_operation(call.first(), environment)?,
                ..Type::containing(Kind::Scope, Some(types.result(call.first(), environment)?))
            })
        },
    },
    translate: |compiler, call, _, frame| start(compiler, call, false, frame),
};

pub const ASYNC_DETACHED: Unit = Unit {
    method: Method {
        name: "asyncDetached",
        model: "Starts a coroutine in a new scope that a cancellation of the scope around it does not cancel.",
        sends: false,
        needs_yield: false,
        result: ASYNC.method.result,
    },
    translate: |compiler, call, _, frame| start(compiler, call, true, frame),
};

fn start(compiler: &mut Compiler, call: &Call, is_detached: bool, frame: &Rc<Frame>) -> Result<String> {
    let Some(callback) = call.first() else { return compiler.unknown_result(call, frame) };
    let callable = compiler.types.of(callback, &frame.environment)?;
    if callable.kind != Kind::Closure {
        return unsupported(call.at, format_args!("coroutine of the type {}", callable.kind));
    }
    if let Some(name) = callable.closures.iter().find_map(|closure| facade_method(&closure.function)) {
        return unsupported(call.at, format_args!("coroutine of Workflow::{name}()"));
    }
    let closure = compiler.expression(callback, frame)?;
    compiler.scopes = true;

    compiler.call("async", vec![("closure", closure), ("detached", tla::boolean(is_detached).into())], frame, call.at)
}
