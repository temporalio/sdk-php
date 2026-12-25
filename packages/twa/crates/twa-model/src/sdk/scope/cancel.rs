use crate::sdk::effects::nothing;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const CANCEL: Method = Method::new(
    "Temporal\\Workflow\\CancellationScopeInterface::cancel",
    |_| Effect { calls: true, ..nothing() },
    Form::Command(|given| format!("[call |-> \"cancel\", scope |-> {}.scope, reason |-> {}]", given.operand(0), given.operand(1))),
)
.compares(&[0]);
