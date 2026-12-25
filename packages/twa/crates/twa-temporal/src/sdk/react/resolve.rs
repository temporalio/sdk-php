use crate::sdk::effects::nothing;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const DEFERRED_RESOLVE: Method = Method::command("React\\Promise\\Deferred::resolve", |_| Effect { calls: true, ..nothing() }).compares(&[0]);
