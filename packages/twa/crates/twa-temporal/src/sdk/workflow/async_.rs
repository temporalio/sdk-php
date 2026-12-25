use crate::sdk::effects::scope;
use crate::sdk::method::Method;

pub const ASYNC: Method = Method::command("Temporal\\Workflow::async", scope);
