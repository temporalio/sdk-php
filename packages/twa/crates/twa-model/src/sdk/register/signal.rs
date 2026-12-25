use super::handler::{Handler, MessageKind};
use super::{REGISTRY, dynamic, named, register};
use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const REGISTER_SIGNAL: Method = Method {
    state: REGISTRY,
    compared: Some(&[0]),
    handler: Handler::named(MessageKind::Signal, None),
    ..Method::new(
        "Temporal\\Workflow::registerSignal",
        |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") },
        Form::Command(|given| register("signal", given.operand(0), &named(given, "Signals", 1), "<<>>")),
    )
};

pub const REGISTER_DYNAMIC_SIGNAL: Method = Method {
    state: REGISTRY,
    compared: Some(&[]),
    handler: Handler::dynamic(MessageKind::Signal, None),
    ..Method::new(
        "Temporal\\Workflow::registerDynamicSignal",
        |_| Effect { calls: true, ..instance("Temporal\\Workflow\\WorkflowContextInterface") },
        Form::Command(|given| register("dynamicSignal", "Null", &dynamic(given, "Signals", 0), "<<>>")),
    )
};
