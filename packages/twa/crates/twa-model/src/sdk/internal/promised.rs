use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub(in crate::sdk) const PROMISED: &str = "promises of a list";

pub const PROMISED_ROW: Method = Method::new(PROMISED, |_| later(&[]), Form::Command(|given| format!("[call |-> \"promised\", values |-> {}]", given.list(0))));
