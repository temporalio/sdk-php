use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const IS_CANCELLED: Method = Method::new(
    "Temporal\\Workflow\\CancellationScopeInterface::isCancelled",
    |_| Effect::pure(Content::bool()),
    Form::Value(|given| format!("{}.scopes[{}.scope].cancelled", given.state, given.operand(0))),
);
