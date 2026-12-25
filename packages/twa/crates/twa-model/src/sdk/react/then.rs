use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const THEN: Method = Method::new(
    "React\\Promise\\PromiseInterface::then",
    |operands| later(&operands[1..]),
    Form::Command(|given| {
        let (promise, success, failure) = (given.promise(0), given.callback(1), given.callback(2));

        format!("[call |-> \"then\", promise |-> {promise}, success |-> {success}, failure |-> {failure}, keeps |-> FALSE]")
    }),
);
