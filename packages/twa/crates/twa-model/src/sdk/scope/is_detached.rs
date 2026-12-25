use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const IS_DETACHED: Method = Method::new(
    "Temporal\\Workflow\\CancellationScopeInterface::isDetached",
    |_| Effect::pure(Content::bool()),
    Form::Value(|given| format!("{}.scopes[{}.scope].detached", given.state, given.operand(0))),
);
