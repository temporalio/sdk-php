use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const ANY: Method = Method::new(
    "Temporal\\Promise::any",
    |_| later(&[]),
    Form::Command(|given| format!("[call |-> \"any\", promises |-> {}, links |-> <<>>]", given.promises(0))),
)
.takes(|| vec![promised()]);
