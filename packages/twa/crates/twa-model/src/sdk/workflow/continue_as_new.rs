use crate::sdk::effects::sending;
use crate::sdk::method::{Form, Method};

pub const CONTINUE_AS_NEW: Method = Method::new(
    "Temporal\\Workflow::continueAsNew",
    |_| sending("ContinueAsNew"),
    Form::Command(|given| format!("[call |-> \"continueAsNew\", name |-> {}, args |-> {}]", given.operand(0), given.payloads(1))),
)
.compares(&[]);
