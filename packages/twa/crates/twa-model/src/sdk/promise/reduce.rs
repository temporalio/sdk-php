use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const REDUCE: Method = Method::new(
    "Temporal\\Promise::reduce",
    |operands| later(&operands[1..2]),
    Form::Command(|given| {
        let reducer = given.operand(1);

        format!(
            "[call |-> \"reduce\", values |-> Append({}, {}), reducer |-> [into |-> \"\"] @@ {reducer}, names |-> Parameters({reducer})]",
            given.list(0),
            given.operand(2),
        )
    }),
);
