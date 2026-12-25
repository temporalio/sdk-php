use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const DEFERRED: Method = Method::command("React\\Promise\\Deferred::__construct", |_| instance("React\\Promise\\Deferred"));
