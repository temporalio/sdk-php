use super::handler::{Handler, MessageKind};
use super::{REGISTRY, dynamic, named, register};
use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const REGISTER_UPDATE: Method = Method {
    state: REGISTRY,
    compared: Some(&[0]),
    handler: Handler::named(MessageKind::Update, Some(2)),
    ..Method::new(
        "Temporal\\Workflow::registerUpdate",
        |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") },
        Form::Command(|given| register("update", given.operand(0), &named(given, "Updates", 1), &named(given, "Updates", 2))),
    )
};

pub const REGISTER_DYNAMIC_UPDATE: Method = Method {
    state: REGISTRY,
    compared: Some(&[]),
    handler: Handler::dynamic(MessageKind::Update, Some(1)),
    ..Method::new(
        "Temporal\\Workflow::registerDynamicUpdate",
        |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") },
        Form::Command(|given| register("dynamicUpdate", "Null", &dynamic(given, "Updates", 0), &dynamic(given, "Updates", 1))),
    )
};
