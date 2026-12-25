use crate::sdk::effects::{declared, later};
use crate::sdk::method::{Form, Method};

pub const GET_RESULT: Method = Method::new(
    "Temporal\\Workflow\\NexusOperationHandle::getResult",
    |_| later(&[]),
    Form::Value(|given| format!("[promise |-> {}.promise]", given.operand(0))),
);

pub const GET_OPERATION_TOKEN: Method = Method {
    detail: Some("operationToken"),
    ..Method::new(
        "Temporal\\Workflow\\NexusOperationHandle::getOperationToken",
        |_| declared("?string"),
        Form::Value(|given| format!("{}.token", given.operand(0))),
    )
};
