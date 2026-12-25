use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const GET_CURRENT_CONTEXT: Method = Method::value("Temporal\\Workflow::getCurrentContext", |_| instance("Temporal\\Internal\\Workflow\\ScopeContext"));
