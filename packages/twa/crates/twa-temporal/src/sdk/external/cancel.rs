use crate::sdk::effects::sending;
use crate::sdk::method::Method;
use crate::sdk::operation::{Kind, Operation};
use crate::sdk::takes::Take;

pub const CANCEL: Method = Method {
    operation: Some(|_| Operation { kind: Kind::External, names: vec!["CancelExternalWorkflow".into()] }),
    ..Method::command("Temporal\\Workflow\\ExternalWorkflowStubInterface::cancel", |_| sending("CancelExternalWorkflow"))
        .takes(|| vec![Take::Field(0, vec!["execution", "id"])])
        .compares(&[0])
};
