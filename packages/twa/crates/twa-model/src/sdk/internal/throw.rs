use crate::sdk::effects::{failing, named};
use crate::sdk::method::{Form, Method};

pub(in crate::sdk) const THROW: &str = "wrong use of the SDK";

pub const THROW_ROW: Method = Method::new(
    THROW,
    |operands| failing(named(operands.first()).unwrap_or_else(|| "Error".into())),
    Form::Command(|given| given.misuse(given.operand(0), given.operand(1))),
);
