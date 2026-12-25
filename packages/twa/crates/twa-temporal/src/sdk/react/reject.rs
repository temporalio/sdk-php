use super::resolve::DEFERRED_RESOLVE;
use crate::sdk::method::Method;

pub const DEFERRED_REJECT: Method = Method { name: "React\\Promise\\Deferred::reject", ..DEFERRED_RESOLVE };
