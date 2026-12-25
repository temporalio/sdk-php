use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;

pub const MAP: Method = Method::new(
    "Temporal\\Promise::map",
    |operands| later(&operands[2..]),
    Form::Command(|given| {
        format!("[call |-> \"map\", promises |-> {}, success |-> {}, keys |-> KeysOf({})]", given.promises(0), given.callback(2), given.operand(1))
    }),
)
.takes(|| vec![promised(), Take::Parameter(0), Take::Parameter(1)]);
