use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const REJECT: Method =
    Method::new("Temporal\\Promise::reject", |_| later(&[]), Form::Command(|given| format!("[call |-> \"rejected\", value |-> {}]", given.operand(0))));
