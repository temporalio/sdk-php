use crate::sdk::effects::nothing;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const ON_CANCEL: Method =
    Method { gives: Some(0), ..Method::command("Temporal\\Workflow\\CancellationScopeInterface::onCancel", |_| Effect { calls: true, ..nothing() }) };
