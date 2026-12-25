use crate::sdk::effects::{later, promised};
use crate::sdk::interval::{part, seconds};
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const AWAIT_WITH_TIMEOUT: Method = Method {
    awaits: true,
    compared: Some(&[1]),
    condition: Some("IsFree"),
    ..Method::new(
        "Temporal\\Workflow::awaitWithTimeout",
        |operands| Effect { result: promised(Content::bool()), sends: Some("NewTimer".into()), ..later(&operands[1..]) },
        Form::Command(|given| {
            let (seconds, milliseconds, conditions) = (seconds(given, 0), part(given, 0), given.list(1));

            format!("[call |-> \"awaitWithTimeout\", seconds |-> {seconds}, milliseconds |-> {milliseconds}, closures |-> {conditions}]")
        }),
    )
};
