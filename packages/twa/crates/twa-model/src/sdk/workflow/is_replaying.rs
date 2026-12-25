use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const IS_REPLAYING: Method =
    Method::new("Temporal\\Workflow::isReplaying", |_| Effect::pure(Content::bool()), Form::Value(|given| format!("{}.replay", given.state)));
