use crate::sdk::effects::sending;
use crate::sdk::method::{Form, Method};
use crate::sdk::operation::external;
use crate::sdk::takes::Take;

pub const CANCEL: Method = Method {
    operation: Some(|_| external(vec!["CancelExternalWorkflow".into()])),
    compared: Some(&[0]),
    ..Method::new(
        "Temporal\\Workflow\\ExternalWorkflowStubInterface::cancel",
        |_| sending("CancelExternalWorkflow"),
        Form::Command(|given| format!("[call |-> \"cancelExternal\", workflow |-> {}]", given.operand(0))),
    )
    .takes(|| vec![Take::Field(0, vec!["execution", "id"])])
};
