use crate::sdk::effects::nothing;
use crate::sdk::method::Method;

pub const MAIN: Method = Method::command("main", |_| nothing());
