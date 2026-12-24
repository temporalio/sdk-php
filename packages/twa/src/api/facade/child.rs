use super::{Call, Method, Unit};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, StubOptions, Type};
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
    translate: |compiler, call, _, frame| {
        compiler.in_options(true, |compiler| compiler.values(call.arguments, frame))?;

        compiler.call("childStub", vec![], frame, call.at)
    },
};

pub const NEW_UNTYPED_CHILD_WORKFLOW_STUB: Unit = Unit {
    method: Method {
        name: "newUntypedChildWorkflowStub",
        model: "A stub for one child workflow that the first argument names.",
        sends: false,
        needs_yield: false,
        result: |types, call, environment| {
            let workflow = call.first().map(|name| types.child_type(name, environment)).transpose()?;
            let options = StubOptions { workflow, ..call.options(types, 1, environment)? };
            Ok(Type { options, ..Kind::Child.into() })
        },
    },
    translate: untyped_stub,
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

fn untyped_stub(compiler: &mut Compiler, call: &Call, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let Some(name) = call.first() else { return compiler.unknown_result(call, frame) };
    let name = compiler.child_stub_name(name, frame)?;
    let [name] = compiler.then_evaluate([name], &call.values(1), frame, call.at)?;

    compiler.call("childStub", vec![("name", name)], frame, call.at)
}

fn translate(compiler: &mut Compiler, call: &Call, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let options = compiler.types.stub_options(call.argument(2, "options"), &frame.environment)?;
    let name = compiler.operation_name(call.arguments, "type", frame, call.at)?;
    let payload = compiler.array_payload(call.argument(1, "args"), frame)?;
    let payload = compiler.then_evaluate_options(payload, call.arguments, frame, call.at)?;
    let payload = compiler.kept_payload(&name, payload, frame, call.at)?;

    compiler.for_each_name(&name, frame, call.at, &mut |compiler, name| {
        compiler.record_results(name, kind, call.at)?;
        let operation = vec![("args", payload.clone()), ("stub", "0".into()), ("result", "TRUE".into())];
        compiler.start_child(name, operation, options.clone(), frame, call.at)
    })
}
