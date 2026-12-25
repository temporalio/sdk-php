use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const IS_REPLAYING: Method = Method::value("Temporal\\Workflow::isReplaying", |_| Effect::pure(Content::bool()));
