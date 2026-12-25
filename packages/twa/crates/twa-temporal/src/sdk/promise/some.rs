use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const SOME: Method = Method::command("Temporal\\Promise::some", |_| later(&[])).takes(|| vec![promised(), Take::Parameter(0), Take::Parameter(1)]);
