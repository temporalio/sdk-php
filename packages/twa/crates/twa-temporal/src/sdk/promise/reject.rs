use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const REJECT: Method = Method::command("Temporal\\Promise::reject", |_| later(&[]));
