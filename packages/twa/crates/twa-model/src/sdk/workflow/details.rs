use crate::sdk::effects::{anything, nothing};
use crate::sdk::method::{Form, Method};

const DETAILS: Option<(&str, &str)> = Some(("details", "Null"));

pub const GET_CURRENT_DETAILS: Method =
    Method { state: DETAILS, ..Method::new("Temporal\\Workflow::getCurrentDetails", |_| anything(), Form::Value(|given| format!("{}.details", given.state))) };

pub const SET_CURRENT_DETAILS: Method = Method {
    state: DETAILS,
    ..Method::new(
        "Temporal\\Workflow::setCurrentDetails",
        |_| nothing(),
        Form::Command(|given| format!("[call |-> \"setDetails\", value |-> {}]", given.operand(0))),
    )
};
