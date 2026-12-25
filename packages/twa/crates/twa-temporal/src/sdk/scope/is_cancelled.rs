use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const IS_CANCELLED: Method = Method::value("Temporal\\Workflow\\CancellationScopeInterface::isCancelled", |_| Effect::pure(Content::bool()));
