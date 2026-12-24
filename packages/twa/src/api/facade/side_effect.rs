use super::{Call, Method, Unit};
use crate::ast::Expr;
use crate::compiler::{Compiler, OPAQUE};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::types::Type;
use std::rc::Rc;

pub const SIDE_EFFECT: Unit = Unit {
    method: Method {
        name: "sideEffect",
        model: "The callback runs one time. A replay takes the recorded value.",
        sends: true,
        needs_yield: false,
        result: |types, call, environment| Ok(Type::promise(types.result(call.first(), environment)?)),
    },
    translate,
};

fn translate(compiler: &mut Compiler, call: &Call, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let Some(callback) = call.first() else { return compiler.unknown_result(call, frame) };
    evaluate_options(compiler, call, 1, frame)?;
    let value = value(compiler, callback, frame)?;

    record(compiler, &value, frame, call)
}

pub fn evaluate_options(compiler: &mut Compiler, call: &Call, position: usize, frame: &Rc<Frame>) -> Result<Vec<String>> {
    compiler.in_options(true, |compiler| compiler.operands(&call.values(position), frame))
}

pub fn record(compiler: &mut Compiler, value: &str, frame: &Rc<Frame>, call: &Call) -> Result<String> {
    compiler.call("sideEffect", vec![("value", format!("IF Recorded(s) THEN Null ELSE {value}"))], frame, call.at)
}

fn value(compiler: &mut Compiler, callback: &Expr, frame: &Rc<Frame>) -> Result<String> {
    let Some(closure) = compiler.types.of(callback, &frame.environment)?.closure().cloned() else {
        return Err(Error::at(&callback.at, "The side effect must be a closure"));
    };
    if compiler.types.returned(&closure)?.is_opaque() {
        compiler.check_effect_changes(&closure, frame)?;
        return Ok(OPAQUE.into());
    }

    Ok(format!("Decoded({})", compiler.call_closure(&closure, callback, &[], frame)?))
}
