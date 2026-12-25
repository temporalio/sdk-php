use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const ALL: Method = Method::command("Temporal\\Promise::all", |_| later(&[])).takes(|| vec![promised(), Take::Parameter(0)]);
