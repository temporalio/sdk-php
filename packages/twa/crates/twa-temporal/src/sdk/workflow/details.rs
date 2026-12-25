use crate::sdk::effects::{anything, nothing};
use crate::sdk::method::Method;

pub const GET_CURRENT_DETAILS: Method = Method::value("Temporal\\Workflow::getCurrentDetails", |_| anything());

pub const SET_CURRENT_DETAILS: Method = Method::command("Temporal\\Workflow::setCurrentDetails", |_| nothing());
