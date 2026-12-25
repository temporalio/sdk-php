use crate::sdk::effects::later;
use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const CATCH: Method =
    Method::command("React\\Promise\\PromiseInterface::catch", |operands| later(&operands[1..2])).takes(|| vec![Take::Parameter(0), Take::Parameter(1)]);
