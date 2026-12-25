use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const ALL_HANDLERS_FINISHED: Method = Method::new(
    "Temporal\\Workflow::allHandlersFinished",
    |_| Effect::pure(Content::bool()),
    Form::Value(|given| format!("HandlersFinished({})", given.state)),
);
