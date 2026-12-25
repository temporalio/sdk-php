use crate::sdk::effects::anything;
use crate::sdk::method::Method;

pub const GET_INSTANCE: Method = Method::value("Temporal\\Workflow::getInstance", |_| anything());
