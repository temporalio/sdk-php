use crate::sdk::effects::anything;
use crate::sdk::method::Method;
use crate::sdk::takes::Take;

const STUB: &str = "stub of a child workflow";

pub const CHILD_STUB: Method = Method::command(STUB, |_| anything());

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
