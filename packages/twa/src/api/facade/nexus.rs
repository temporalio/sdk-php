use super::{Method, Unit};
use crate::types::{Kind, Type};

pub const NEW_NEXUS_SERVICE_STUB: Unit = Unit {
    method: Method {
        name: "newNexusServiceStub",
        model: "A stub for the operations of a Nexus service. A call of a method starts an operation.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| {
            Ok(Type { class: call.class(types, environment)?, options: call.options(types, 1, environment)?, ..Kind::Nexus.into() })
        },
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};

pub const NEW_UNTYPED_NEXUS_SERVICE_STUB: Unit = Unit {
    method: Method {
        name: "newUntypedNexusServiceStub",
        model: "A stub without an interface. `execute()` and `start()` start the operation that the first argument names.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| Ok(Type { options: call.options(types, 0, environment)?, ..Kind::Nexus.into() }),
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};

pub const EXECUTE_NEXUS_OPERATION: Unit = Unit {
    method: Method {
        name: "executeNexusOperation",
        model: "Starts a Nexus operation. The world gives its results and its failures.",
        sends: true,
        needs_yield: false,
        result: |types, call, environment| types.declared_result(call.arguments, 3, environment),
    },
    translate: |compiler, call, kind, frame| {
        let options = compiler.types.stub_options(call.argument(2, "options"), &frame.environment)?;

        compiler.execute_nexus(call.arguments, options, kind, frame, call.at)
    },
};
