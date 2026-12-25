use crate::sdk::effects::{declared, later};
use crate::sdk::method::Method;

pub const GET_RESULT: Method = Method::value("Temporal\\Workflow\\NexusOperationHandle::getResult", |_| later(&[]));

pub const GET_OPERATION_TOKEN: Method = Method::value("Temporal\\Workflow\\NexusOperationHandle::getOperationToken", |_| declared("?string"));
