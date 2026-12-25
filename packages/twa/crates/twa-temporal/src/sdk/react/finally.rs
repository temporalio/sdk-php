use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const FINALLY: Method = Method::command("React\\Promise\\PromiseInterface::finally", |operands| later(&operands[1..]));
