use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const RACE: Method = Method::command("Temporal\\Promise::race", |_| later(&[])).takes(|| vec![promised()]);
