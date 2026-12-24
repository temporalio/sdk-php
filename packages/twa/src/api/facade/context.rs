use super::{Method, Unit};
use crate::types::{CONTEXT, Kind, Type};

pub const GET_CURRENT_CONTEXT: Unit = Unit {
    method: Method {
        name: "getCurrentContext",
        model: "The context of the workflow. Its methods are the methods of `Workflow` with the same name.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Type::opaque(CONTEXT)),
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};

pub const GET_INFO: Unit = Unit {
    method: Method {
        name: "getInfo",
        model: "An object with values that the model does not know. The name of the workflow type, the memo and the search attributes can be known.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Type::opaque("Temporal\\Workflow\\WorkflowInfo")),
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};

pub const GET_LOGGER: Unit = Unit {
    method: Method {
        name: "getLogger",
        model: "A logger that does nothing. The model keeps the effects of the arguments of its calls.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Kind::Logger.into()),
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};
