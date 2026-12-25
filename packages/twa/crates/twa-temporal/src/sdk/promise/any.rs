use super::promised;
use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const ANY: Method = Method::command("Temporal\\Promise::any", |_| later(&[])).takes(|| vec![promised()]);
