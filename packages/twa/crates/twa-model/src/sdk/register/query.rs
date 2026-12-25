use super::handler::{Handler, MessageKind};
use super::{REGISTRY, register};
use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const REGISTER_QUERY: Method = Method {
    state: REGISTRY,
    handler: Handler::named(MessageKind::Query, None),
    ..Method::new(
        "Temporal\\Workflow::registerQuery",
        |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") },
        Form::Command(|given| register("query", given.operand(0), "<<>>", "<<>>")),
    )
};

pub const REGISTER_DYNAMIC_QUERY: Method = Method {
    state: REGISTRY,
    handler: Handler::dynamic(MessageKind::Query, None),
    ..Method::new(
        "Temporal\\Workflow::registerDynamicQuery",
        |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") },
        Form::Command(|_| register("dynamicQuery", "Null", "<<>>", "<<>>")),
    )
};
