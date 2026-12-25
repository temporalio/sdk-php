use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const THEN: Method = Method::command("React\\Promise\\PromiseInterface::then", |operands| later(&operands[1..]));
