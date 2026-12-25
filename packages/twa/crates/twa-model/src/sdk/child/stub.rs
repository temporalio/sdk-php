use crate::sdk::effects::anything;
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;

const STUB: &str = "stub of a child workflow";

pub const CHILD_STUB: Method = Method::new(STUB, |_| anything(), Form::Command(|_| "[call |-> \"childStub\"]".into()));

pub const NEW_CHILD_WORKFLOW_STUB: Method =
    Method::object("Temporal\\Workflow::newChildWorkflowStub", "Temporal\\Internal\\Workflow\\ChildWorkflowProxy", &["contract", "options", "stub"], || {
        vec![Take::Parameter(0), Take::Parameter(1), Take::Row(STUB, vec![])]
    });

pub const NEW_UNTYPED_CHILD_WORKFLOW_STUB: Method = Method::object(
    "Temporal\\Workflow::newUntypedChildWorkflowStub",
    "Temporal\\Internal\\Workflow\\ChildWorkflowStub",
    &["workflow", "options", "stub"],
    || vec![Take::Parameter(0), Take::Parameter(1), Take::Row(STUB, vec![])],
);
