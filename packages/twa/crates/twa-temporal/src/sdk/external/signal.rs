use crate::sdk::effects::sending;
use crate::sdk::method::Method;
use crate::sdk::operation::{Kind, Operation};
use crate::sdk::takes::Take;

pub const SIGNAL: Method = Method {
    operation: Some(|operands| Operation::named(Kind::External, &operands[1])),
    ..Method::command("Temporal\\Workflow\\ExternalWorkflowStubInterface::signal", |_| sending("SignalExternalWorkflow"))
        .takes(|| vec![Take::Field(0, vec!["execution", "id"]), Take::Parameter(1), Take::Parameter(2)])
        .compares(&[0, 1])
};
