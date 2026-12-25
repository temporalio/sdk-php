use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const NAME: &str = "Temporal\\Workflow::isReplaying";
pub const IS_REPLAYING: Method = Method::value(NAME, |_| Effect::pure(Content::bool()));
