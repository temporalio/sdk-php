use crate::sdk::effects::sending;
use crate::sdk::interval::{part, seconds};
use crate::sdk::method::{Form, Method};

pub const TIMER: Method = Method::new(
    "Temporal\\Workflow::timer",
    |_| sending("NewTimer"),
    Form::Command(|given| format!("[call |-> \"timer\", seconds |-> {}, milliseconds |-> {}]", seconds(given, 0), part(given, 0))),
)
.compares(&[]);
