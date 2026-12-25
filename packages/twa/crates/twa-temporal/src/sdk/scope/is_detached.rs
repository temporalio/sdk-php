use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const IS_DETACHED: Method = Method::value("Temporal\\Workflow\\CancellationScopeInterface::isDetached", |_| Effect::pure(Content::bool()));
