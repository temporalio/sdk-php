use crate::sdk::effects::later;
use crate::sdk::method::{Form, Method};

pub const DEFERRED_PROMISE: Method =
    Method::new("React\\Promise\\Deferred::promise", |_| later(&[]), Form::Value(|given| format!("[promise |-> {}.deferred]", given.operand(0))));
