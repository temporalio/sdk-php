use super::{Method, Unit};
use crate::api::stubs;
use crate::compiler::unsupported;
use crate::types::{Kind, Type};

pub const NEW_EXTERNAL_WORKFLOW_STUB: Unit = Unit {
    method: Method {
        name: "newExternalWorkflowStub",
        model: "A stub for another workflow. A call of a signal method sends a signal to it.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| Ok(Type { class: call.class(types, environment)?, ..Kind::External.into() }),
    },
    translate: |compiler, call, _, frame| match (call.first(), call.argument(1, "execution")) {
        (None, _) => compiler.unknown_result(call.arguments, frame),
        (_, Some(execution)) => compiler.external_target(execution, frame),
        _ => unsupported(call.at, "external workflow stub without an execution"),
    },
};

pub const NEW_UNTYPED_EXTERNAL_WORKFLOW_STUB: Unit = Unit {
    method: Method {
        name: "newUntypedExternalWorkflowStub",
        model: "A stub for another workflow. `signal()` sends a signal to it and `cancel()` requests its cancellation.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| Ok(Type { options: stubs::external(types, call.first(), environment)?, ..Kind::External.into() }),
    },
    translate: |compiler, call, _, frame| match call.first() {
        Some(execution) => compiler.external_target(execution, frame),
        None => compiler.unknown_result(call.arguments, frame),
    },
};
