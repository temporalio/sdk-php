use super::{Method, Unit};
use crate::tla;
use crate::types::{Kind, Type};

pub const CONTINUE_AS_NEW: Unit = Unit {
    method: Method {
        name: "continueAsNew",
        model: "Ends the run with the status `continued`.",
        sends: true,
        needs_yield: false,
        result: |_, _, _| Ok(Type::promise(Kind::Mixed)),
    },
    translate: |compiler, call, _, frame| {
        let name = compiler.name_argument(call.arguments, "type", frame, call.at)?;
        let payload = compiler.array_payload(call.argument(1, "args"), frame)?;

        compiler.call("continueAsNew", vec![("name", tla::string(&name)), ("args", payload)], frame, call.at)
    },
};

pub const NEW_CONTINUE_AS_NEW_STUB: Unit = Unit {
    method: Method {
        name: "newContinueAsNewStub",
        model: "A stub for the next run. A call of the workflow method ends the run as `Workflow::continueAsNew()` does.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| Ok(Type { class: call.class(types, environment)?, ..Kind::ContinueAsNew.into() }),
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};
