use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::{Content, Kinds};

pub const GET_STACK_TRACE: Method = Method::value("Temporal\\Workflow::getStackTrace", |_| Effect::pure(Content::any_of(Kinds::TEXT)));
