use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const FINALLY: Method = Method::new(
    "React\\Promise\\PromiseInterface::finally",
    |operands| later(&operands[1..]),
    Form::Command(|given| {
        let (promise, callback) = (given.promise(0), given.callback(1));

        format!("[call |-> \"then\", promise |-> {promise}, success |-> {callback}, failure |-> {callback}, keeps |-> TRUE]")
    }),
);
