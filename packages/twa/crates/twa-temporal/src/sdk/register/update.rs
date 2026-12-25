use super::handler::{Handler, MessageKind};
use crate::sdk::effects::instance;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const REGISTER_UPDATE: Method = Method {
    compared: Some(&[0]),
    handler: Handler::named(MessageKind::Update, Some(2)),
    ..Method::command("Temporal\\Workflow::registerUpdate", |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") })
};

pub const REGISTER_DYNAMIC_UPDATE: Method = Method {
    compared: Some(&[]),
    handler: Handler::dynamic(MessageKind::Update, Some(1)),
    ..Method::command("Temporal\\Workflow::registerDynamicUpdate", |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") })
};
