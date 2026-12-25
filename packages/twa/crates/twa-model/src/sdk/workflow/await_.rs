use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const AWAIT: Method = Method {
    awaits: true,
    compared: Some(&[0]),
    condition: Some("IsFree"),
    ..Method::new("Temporal\\Workflow::await", later, Form::Command(|given| format!("[call |-> \"await\", closures |-> {}]", given.list(0))))
};
