use crate::sdk::effects::{anything, instance, named};
use crate::sdk::method::Method;
use twa_ir::effect::{Effect, Throws};

pub const CLIENT_CALL: &str = "a call of a client";

pub const CLIENT_CALL_ROW: Method = Method::value(CLIENT_CALL, |operands| {
    let result = named(operands.get(1)).map_or_else(anything, |class| instance(&class));

    Effect { throws: Throws::Any, ..result }
});
