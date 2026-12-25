use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const RACE: Method = Method::new(
    "Temporal\\Promise::race",
    |_| later(&[]),
    Form::Command(|given| format!("[call |-> \"race\", promises |-> {}, links |-> <<>>]", given.promises(0))),
)
.takes(|| vec![promised()]);
