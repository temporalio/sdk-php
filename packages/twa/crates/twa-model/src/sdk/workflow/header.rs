use crate::sdk::effects::{declared, instance};
use crate::sdk::method::{Form, Method};

pub const GET_HEADER: Method = Method::new(
    "Temporal\\Internal\\Workflow\\WorkflowContext::getHeader",
    |_| instance("Temporal\\Interceptor\\HeaderInterface"),
    Form::Value(|_| "Opaque".into()),
);

pub const GET_VALUE: Method = Method::new("Temporal\\Interceptor\\HeaderInterface::getValue", |_| declared("mixed"), Form::Value(|_| "Opaque".into()));

pub const IS_EMPTY: Method = Method::new("Temporal\\Interceptor\\HeaderInterface::isEmpty", |_| declared("bool"), Form::Value(|_| "Opaque".into()));
