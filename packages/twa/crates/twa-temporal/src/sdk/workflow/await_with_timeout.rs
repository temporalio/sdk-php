use crate::sdk::effects::{later, promised};
use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const AWAIT_WITH_TIMEOUT: Method = Method {
    awaits: true,
    compared: Some(&[1]),
    ..Method::command("Temporal\\Workflow::awaitWithTimeout", |operands| Effect {
        result: promised(Content::bool()),
        sends: Some("NewTimer".into()),
        ..later(&operands[1..])
    })
};
