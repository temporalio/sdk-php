use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;

pub const ALL: Method = Method::new(
    "Temporal\\Promise::all",
    |_| later(&[]),
    Form::Command(|given| format!("[call |-> \"all\", promises |-> {}, keys |-> KeysOf({})]", given.promises(0), given.operand(1))),
)
.takes(|| vec![promised(), Take::Parameter(0)]);
