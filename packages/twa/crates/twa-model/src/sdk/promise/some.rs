use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;

pub const SOME: Method = Method::new(
    "Temporal\\Promise::some",
    |_| later(&[]),
    Form::Command(|given| {
        let [_, list, count] = given.operands else { unreachable!("the operands of some()") };

        format!("[call |-> \"some\", promises |-> {}, keys |-> KeysOf({list}), count |-> {count}]", given.promises(0))
    }),
)
.takes(|| vec![promised(), Take::Parameter(0), Take::Parameter(1)]);
