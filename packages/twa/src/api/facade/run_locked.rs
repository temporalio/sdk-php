use super::{Method, Unit};
use crate::compiler::WORKFLOW_OBJECT;
use crate::types::{Kind, Type, WORKFLOW};

pub const RUN_LOCKED: Unit = Unit {
    method: Method {
        name: "runLocked",
        model: "The model runs the method of the SDK: a coroutine waits for the mutex, runs the callback and releases the mutex.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| Ok(Type::containing(Kind::Scope, Some(types.result(call.argument(1, "callable"), environment)?))),
    },
    translate: |compiler, call, _, frame| {
        let method = compiler.project.method_at(call.at, WORKFLOW, call.name)?;

        compiler.inline_method(WORKFLOW, &method, WORKFLOW_OBJECT.into(), call.arguments, frame, call.at)
    },
};
