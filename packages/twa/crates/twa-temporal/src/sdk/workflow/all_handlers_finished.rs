use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const ALL_HANDLERS_FINISHED: Method = Method::value("Temporal\\Workflow::allHandlersFinished", |_| Effect::pure(Content::bool()));
