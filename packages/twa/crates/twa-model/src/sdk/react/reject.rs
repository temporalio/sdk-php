use super::resolve::DEFERRED_RESOLVE;
use crate::sdk::method::{Form, Method};

pub const DEFERRED_REJECT: Method = Method {
    name: "React\\Promise\\Deferred::reject",
    form: Form::Command(|given| format!("[call |-> \"reject\", promise |-> {}.deferred, value |-> {}]", given.operand(0), given.operand(1))),
    ..DEFERRED_RESOLVE
};
