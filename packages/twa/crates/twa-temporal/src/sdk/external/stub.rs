use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const NEW_EXTERNAL_WORKFLOW_STUB: Method =
    Method::object("Temporal\\Workflow::newExternalWorkflowStub", "Temporal\\Internal\\Workflow\\ExternalWorkflowProxy", &["contract", "execution"], || {
        vec![Take::Parameter(0), Take::Parameter(1)]
    });

pub const NEW_UNTYPED_EXTERNAL_WORKFLOW_STUB: Method =
    Method::object("Temporal\\Workflow::newUntypedExternalWorkflowStub", "Temporal\\Internal\\Workflow\\ExternalWorkflowStub", &["execution"], || {
        vec![Take::Parameter(0)]
    });
