use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const NOW: Method = Method::new(
    "Temporal\\Workflow::now",
    |_| instance("DateTimeImmutable"),
    Form::Value(|given| format!("[time |-> {0}.time, frame |-> Len({0}.commands)]", given.state)),
);
