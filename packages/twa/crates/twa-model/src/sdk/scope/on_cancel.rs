use crate::sdk::effects::nothing;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const ON_CANCEL: Method = Method {
    gives: Some(0),
    ..Method::new(
        "Temporal\\Workflow\\CancellationScopeInterface::onCancel",
        |_| Effect { calls: true, ..nothing() },
        Form::Command(|given| format!("[call |-> \"onCancel\", scope |-> {}.scope, handler |-> {}]", given.operand(0), given.callback(1))),
    )
};
