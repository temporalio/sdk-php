use crate::sdk::effects::sending;
use crate::sdk::method::Method;

pub const CONTINUE_AS_NEW: Method = Method::command("Temporal\\Workflow::continueAsNew", |_| sending("ContinueAsNew")).compares(&[]);
