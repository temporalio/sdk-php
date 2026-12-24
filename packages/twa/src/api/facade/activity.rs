use super::{Call, Method, Unit};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type};
use std::rc::Rc;

pub const NEW_ACTIVITY_STUB: Unit = Unit {
    method: Method {
        name: "newActivityStub",
        model: "A stub for the activities of an interface. A call of a method starts an activity.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| {
            Ok(Type { class: call.class(types, environment)?, options: call.options(types, 1, environment)?, ..Kind::Activity.into() })
        },
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};

pub const NEW_UNTYPED_ACTIVITY_STUB: Unit = Unit {
    method: Method {
        name: "newUntypedActivityStub",
        model: "A stub without an interface. `execute()` starts the activity that its first argument names.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| Ok(Type { options: call.options(types, 0, environment)?, ..Kind::Activity.into() }),
    },
    translate: |compiler, call, _, frame| compiler.unknown_result(call.arguments, frame),
};

pub const EXECUTE_ACTIVITY: Unit = Unit {
    method: Method {
        name: "executeActivity",
        model: "Starts an activity. The world gives its results and its failures.",
        sends: true,
        needs_yield: true,
        result: |types, call, environment| types.declared_result(call.arguments, 3, environment),
    },
    translate,
};

fn translate(compiler: &mut Compiler, call: &Call, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let options = compiler.types.stub_options(call.argument(2, "options"), &frame.environment)?;

    compiler.execute_activity(call.arguments, options, kind, frame, call.at)
}
