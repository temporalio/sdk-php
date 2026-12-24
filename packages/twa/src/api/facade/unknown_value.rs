use super::{Method, Unit};
use crate::compiler::OPAQUE;
use crate::types::{Type, UNTYPED};

pub const GET_LAST_COMPLETION_RESULT: Unit = Unit {
    method: Method {
        name: "getLastCompletionResult",
        model: "A value that the model does not know. `assumptions` names the place.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Type::opaque(UNTYPED).or_null()),
    },
    translate: |compiler, call, _, _| {
        compiler.assume_unknown(&format!("the result of Workflow::{}()", call.name), call.at);

        Ok(OPAQUE.into())
    },
};

pub const GET_STACK_TRACE: Unit = Unit {
    method: Method { name: "getStackTrace", result: |_, _, _| Ok(Type::opaque("string")), ..GET_LAST_COMPLETION_RESULT.method },
    ..GET_LAST_COMPLETION_RESULT
};
