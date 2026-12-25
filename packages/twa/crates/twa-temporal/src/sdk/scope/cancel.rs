use crate::sdk::effects::nothing;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const CANCEL: Method = Method::command("Temporal\\Workflow\\CancellationScopeInterface::cancel", |_| Effect { calls: true, ..nothing() }).compares(&[0]);
