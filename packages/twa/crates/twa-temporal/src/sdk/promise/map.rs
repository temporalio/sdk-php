use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const MAP: Method =
    Method::command("Temporal\\Promise::map", |operands| later(&operands[2..])).takes(|| vec![promised(), Take::Parameter(0), Take::Parameter(1)]);
