use crate::sdk::effects::scope;
use crate::sdk::method::Method;

pub const ASYNC_DETACHED: Method = Method::command("Temporal\\Workflow::asyncDetached", scope);
