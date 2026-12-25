use crate::sdk::effects::nothing;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const CANCEL: Method =
    Method { compared: Some(&[0]), ..Method::command("React\\Promise\\PromiseInterface::cancel", |_| Effect { calls: true, ..nothing() }) };
