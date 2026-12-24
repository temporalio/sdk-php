use super::{Call, Method, Unit};
use crate::compiler::Compiler;
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::types::{Kind, StubOptions, Type, UNKNOWN_CHILD_NAME};
use std::rc::Rc;

pub const NEW_CHILD_WORKFLOW_STUB: Unit = Unit {
    method: Method {
        name: "newChildWorkflowStub",
        model: "A stub for one child workflow. A call of the workflow method starts the child. A call of a signal method sends a signal to it.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| {
            Ok(Type { class: call.class(types, environment)?, options: call.options(types, 1, environment)?, ..Kind::Child.into() })
        },
    },
    translate: |compiler, call, _, frame| compiler.call("childStub", vec![], frame, call.at),
};

pub const NEW_UNTYPED_CHILD_WORKFLOW_STUB: Unit = Unit {
    method: Method {
        name: "newUntypedChildWorkflowStub",
        model: "A stub for one child workflow that the first argument names.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| {
            let options = StubOptions {
                workflow: call.class(types, environment).map_err(|_| Error::at(call.at, format!("Unsupported call {}(): {UNKNOWN_CHILD_NAME}", call.name)))?,
                ..call.options(types, 1, environment)?
            };
            Ok(Type { options, ..Kind::Child.into() })
        },
    },
    translate: |compiler, call, _, frame| compiler.call("childStub", vec![], frame, call.at),
};

pub const EXECUTE_CHILD_WORKFLOW: Unit = Unit {
    method: Method {
        name: "executeChildWorkflow",
        model: "Starts a child workflow. The world gives its results and its failures.",
        sends: true,
        needs_yield: true,
        result: |types, call, environment| types.declared_result(call.arguments, 3, environment),
    },
    translate,
};

fn translate(compiler: &mut Compiler, call: &Call, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let options = compiler.types.stub_options(call.argument(2, "options"), &frame.environment)?;
    let name = compiler.name_argument(call.arguments, "type", frame, call.at)?;
    let payload = compiler.array_payload(call.argument(1, "args"), frame)?;
    compiler.record_results(&name, kind, call.at)?;

    compiler.start_child(&name, vec![("args", payload), ("stub", "0".into()), ("result", "TRUE".into())], options, frame, call.at)
}
