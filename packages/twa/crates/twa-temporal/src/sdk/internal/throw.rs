use crate::sdk::effects::{failing, named};
use crate::sdk::method::Method;

pub(in crate::sdk) const THROW: &str = "wrong use of the SDK";

pub const THROW_ROW: Method = Method::command(THROW, |operands| failing(named(operands.first()).unwrap_or_else(|| "Error".into())));
