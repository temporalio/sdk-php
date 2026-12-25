use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;

pub const CATCH: Method = Method::new(
    "React\\Promise\\PromiseInterface::catch",
    |operands| later(&operands[1..2]),
    Form::Command(|given| {
        let (promise, failure) = (given.promise(0), given.callback(1));
        let then = format!("[call |-> \"then\", promise |-> {promise}, success |-> Null, failure |-> {failure}, keeps |-> FALSE]");

        given.is(2, "Null").choose(|| then.clone(), || format!("([classes |-> CaughtBy({}, Subclasses)] @@ {then})", given.operand(2)))
    }),
)
.takes(|| vec![Take::Parameter(0), Take::Parameter(1), Take::Hint(1)]);
