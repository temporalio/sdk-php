use super::{Compiler, OPAQUE, place, unsupported};
use crate::api::limits::Operation;
use crate::api::{self};
use crate::ast::{At, Expr, Node};
use crate::error::{CANNOT_CHECK, Error, Result};
use crate::routine::Frame;
use crate::tla;
use crate::types::{EXECUTION, Kind, MIXED_CANCELLATION, OperationId, StubOptions, Type, argument};
use std::rc::Rc;

const CHILD_WAITS: i64 = 0;
const CHILD_TRIES: i64 = 2;

impl<'a> Compiler<'a> {
    pub(crate) fn start_child(
        &mut self,
        name: &str,
        mut operation: Vec<(&'static str, String)>,
        options: StubOptions,
        frame: &Frame,
        at: &At,
    ) -> Result<String> {
        operation.extend(self.record_limits(name, Operation::Child, &options));
        let cancellation = options.cancellation.unwrap_or(CHILD_TRIES);
        if cancellation == MIXED_CANCELLATION {
            return unsupported(at, "cancellation type of a child workflow");
        }
        if ![CHILD_WAITS, CHILD_TRIES].contains(&cancellation) {
            return api::options::refuse_cancellation(self, "Temporal\\Workflow\\ChildWorkflowOptions", cancellation, frame, at);
        }
        self.results.entry(name.into()).or_default();
        self.children.insert(name.into());
        operation.extend([("name", tla::string(name)), ("wait", tla::boolean(cancellation == CHILD_WAITS).into())]);
        if options.is_abandoned {
            operation.push(("abandoned", tla::boolean(true).into()));
        }
        self.throwable("LogicException")?;

        match options.id {
            OperationId::Generated => {}
            OperationId::Explicit(id) => operation.push(("workflowId", tla::string(&id))),
            OperationId::Unknown | OperationId::Foreign => operation.push(("workflowId", self.unknown_id("child workflow", at))),
        }
        self.call("child", operation, frame, at)
    }

    pub(super) fn foreign_child(&mut self, expression: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let value = match &expression.node {
            Node::Method { owner, name, arguments } => self.method(owner, name, arguments, expression, kind, frame)?,
            Node::StaticMethod { class, name, arguments } => self.static_method(class, name, arguments, expression, kind, frame)?,
            _ => OPAQUE.into(),
        };
        if value == OPAQUE || self.types.returns_unknown_stub(expression, &frame.environment)? {
            let name = if kind.options.workflow.is_some() { vec![("name", OPAQUE.into())] } else { vec![] };
            return self.call("childStub", name, frame, &expression.at);
        }

        Ok(value)
    }

    pub(crate) fn signal_child(&mut self, stub: String, signal: &str, payload: String, missing: String, frame: &Frame, at: &At) -> Result<String> {
        self.throwable("BadMethodCallException")?;
        self.externals.insert(signal.into());

        self.call("signalChild", vec![("stub", stub), ("name", tla::string(signal)), ("args", payload), ("missing", missing)], frame, at)
    }

    pub(crate) fn reach_external(&mut self, call: &str, name: &str, operation: Vec<(&'static str, String)>, frame: &Frame, at: &At) -> Result<String> {
        self.externals.insert(name.into());
        if !self.types.fails(name) {
            self.assume(format!("The tool assumes that the external workflow in {} exists and is open.", place(at)));
        }

        let limits = self.record_limits(name, Operation::External, &StubOptions::default());
        self.call(call, operation.into_iter().chain(limits).collect(), frame, at)
    }

    pub(crate) fn external_target(&mut self, execution: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let id = match &execution.node {
            Node::New { class, arguments } if class == EXECUTION => argument(arguments, 0, "id"),
            _ => None,
        };
        if id.is_none_or(|id| self.project.text(id, frame.environment.constant_scope(id)).is_err()) {
            self.replay_errors.push(Error::refused(&execution.at, "The external workflow ID is not constant", &CANNOT_CHECK));
        }
        if let Some(id) = id
            && let Type { kind: Kind::String, nullable: false, .. } = self.types.of(id, &frame.environment)?
        {
            return self.expression(id, frame);
        }
        self.assume_unknown("the external workflow ID", &execution.at);

        self.opaque(&[execution], frame)
    }
}
