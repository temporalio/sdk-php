use crate::sdk::effects::scope;
use crate::sdk::method::{Form, Method};

pub const ASYNC: Method = Method::new(
    "Temporal\\Workflow::async",
    scope,
    Form::Command(|given| format!("[call |-> \"async\", closure |-> {}, detached |-> FALSE]", given.operand(0))),
);
