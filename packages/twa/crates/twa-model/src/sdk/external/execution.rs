use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const GET_EXECUTION: Method = Method::taken("Temporal\\Workflow\\ExternalWorkflowStubInterface::getExecution", || vec![Take::Field(0, vec!["execution"])]);
