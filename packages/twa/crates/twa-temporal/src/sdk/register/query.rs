use super::handler::{Handler, MessageKind};
use crate::sdk::effects::instance;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const REGISTER_QUERY: Method = Method {
    handler: Handler::named(MessageKind::Query, None),
    ..Method::command("Temporal\\Workflow::registerQuery", |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") })
};

pub const REGISTER_DYNAMIC_QUERY: Method = Method {
    handler: Handler::dynamic(MessageKind::Query, None),
    ..Method::command("Temporal\\Workflow::registerDynamicQuery", |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") })
};
