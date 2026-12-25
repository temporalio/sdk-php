use crate::sdk::effects::sending;
use crate::sdk::method::Method;

pub const TIMER: Method = Method::command("Temporal\\Workflow::timer", |_| sending("NewTimer")).compares(&[]);
