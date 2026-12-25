use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const GET_CHILD_WORKFLOW_TYPE: Method =
    Method::taken("Temporal\\Workflow\\ChildWorkflowStubInterface::getChildWorkflowType", || vec![Take::Field(0, vec!["workflow"])]);
