use crate::sdk::effects::{declared, instance};
use crate::sdk::method::Method;

pub const GET_HEADER: Method =
    Method::value("Temporal\\Internal\\Workflow\\WorkflowContext::getHeader", |_| instance("Temporal\\Interceptor\\HeaderInterface"));

pub const GET_VALUE: Method = Method::value("Temporal\\Interceptor\\HeaderInterface::getValue", |_| declared("mixed"));

pub const IS_EMPTY: Method = Method::value("Temporal\\Interceptor\\HeaderInterface::isEmpty", |_| declared("bool"));
