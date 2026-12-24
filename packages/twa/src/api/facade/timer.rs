use super::{Call, Method, Unit};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{ENCODED_VALUES, Type};
use std::rc::Rc;

pub const TIMER: Unit = Unit {
    method: Method {
        name: "timer",
        model: "An operation that the server ends. Timers with known durations end in the order of the server.",
        sends: true,
        needs_yield: true,
        result: |_, _, _| Ok(Type::promise(Type::opaque(ENCODED_VALUES))),
    },
    translate,
};

fn translate(compiler: &mut Compiler, call: &Call, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let Some(interval) = call.first() else { return compiler.unknown_result(call, frame) };
    let interval = compiler.interval(interval, frame)?;
    let [seconds, milliseconds] = compiler.then_evaluate(interval, &call.values(1), frame, call.at)?;

    compiler.call("timer", vec![("seconds", seconds), ("milliseconds", milliseconds)], frame, call.at)
}
