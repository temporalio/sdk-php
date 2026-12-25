use crate::sdk::effects::scope;
use crate::sdk::method::{Form, Method};

pub const ASYNC_DETACHED: Method = Method::new(
    "Temporal\\Workflow::asyncDetached",
    scope,
    Form::Command(|given| format!("[call |-> \"async\", closure |-> {}, detached |-> TRUE]", given.operand(0))),
);
