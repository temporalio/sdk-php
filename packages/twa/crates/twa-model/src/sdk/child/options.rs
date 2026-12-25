use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const GET_OPTIONS: Method = Method::taken("Temporal\\Workflow\\ChildWorkflowStubInterface::getOptions", || vec![Take::Field(0, vec!["options"])]);
