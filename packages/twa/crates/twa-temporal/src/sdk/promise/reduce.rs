use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const REDUCE: Method = Method::command("Temporal\\Promise::reduce", |operands| later(&operands[1..2]));
