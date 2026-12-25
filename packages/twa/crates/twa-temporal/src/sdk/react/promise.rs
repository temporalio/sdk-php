use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const DEFERRED_PROMISE: Method = Method::value("React\\Promise\\Deferred::promise", |_| later(&[]));
