use crate::sdk::effects::nothing;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const DEFERRED_RESOLVE: Method = Method::new(
    "React\\Promise\\Deferred::resolve",
    |_| Effect { calls: true, ..nothing() },
    Form::Command(|given| format!("[call |-> \"resolve\", promise |-> {}.deferred, value |-> {}]", given.operand(0), given.operand(1))),
)
.compares(&[0]);
