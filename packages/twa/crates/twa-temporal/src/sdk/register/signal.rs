use super::handler::{Handler, MessageKind};
use crate::sdk::effects::instance;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const REGISTER_SIGNAL: Method = Method {
    compared: Some(&[0]),
    handler: Handler::named(MessageKind::Signal, None),
    ..Method::command("Temporal\\Workflow::registerSignal", |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") })
};

pub const REGISTER_DYNAMIC_SIGNAL: Method = Method {
    compared: Some(&[]),
    handler: Handler::dynamic(MessageKind::Signal, None),
    ..Method::command("Temporal\\Workflow::registerDynamicSignal", |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") })
};
