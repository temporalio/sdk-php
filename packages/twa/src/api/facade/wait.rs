use super::{Call, Method, Unit};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{self, Environment, Kind, Type, Types};
use std::rc::Rc;

pub const AWAIT: Unit = Unit {
    method: Method {
        name: "await",
        model: "A promise that the workflow task resolves when one of the conditions is true or one of the promises is settled.",
        sends: false,
        needs_yield: true,
        result: await_result,
    },
    translate: |compiler, call, _, frame| {
        let closures = compiler.closures(call.arguments, frame)?;

        compiler.call("await", vec![("closures", closures)], frame, call.at)
    },
};

pub const AWAIT_WITH_TIMEOUT: Unit = Unit {
    method: Method {
        name: "awaitWithTimeout",
        model: "`await` and a timer. The result is `false` when the timer ends first.",
        sends: true,
        needs_yield: true,
        result: |_, _, _| Ok(Type::promise(Kind::Bool)),
    },
    translate: await_with_timeout,
};

fn await_result(types: &Types, call: &Call, environment: &Rc<Environment>) -> Result<Type> {
    let mut result = types::await_result();
    for argument in call.arguments {
        let kind = types.of(&argument.value, environment)?;
        if kind.is(&[Kind::Promise, Kind::Scope]) {
            result = result.join(kind.element_or_mixed());
        }
    }

    Ok(Type::promise(result))
}

fn await_with_timeout(compiler: &mut Compiler, call: &Call, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let Some(interval) = call.first() else { return compiler.unknown_result(call, frame) };
    let [seconds, milliseconds] = compiler.interval(interval, frame)?;
    let closures = compiler.closures(&call.arguments[1..], frame)?;

    compiler.call("awaitWithTimeout", vec![("seconds", seconds), ("milliseconds", milliseconds), ("closures", closures)], frame, call.at)
}
