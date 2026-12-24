mod activity;
mod child;
mod context;
mod continue_as_new;
mod coroutine;
mod details;
mod external;
mod get_input;
mod get_update_context;
mod nexus;
mod register_dynamic_query;
mod register_dynamic_signal;
mod register_dynamic_update;
mod register_query;
mod register_signal;
mod register_update;
mod run_locked;
mod run_state;
mod side_effect;
mod timer;
mod unknown_value;
mod upsert;
mod uuid;
mod version;
mod wait;

use super::Call;
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Type, Types};
use std::rc::Rc;

pub struct Method {
    pub name: &'static str,
    pub model: &'static str,
    pub sends: bool,
    pub needs_yield: bool,
    pub result: fn(&Types, &Call, &Rc<Environment>) -> Result<Type>,
}

pub type Translate = fn(&mut Compiler, &Call, &Type, &Rc<Frame>) -> Result<String>;

struct Unit {
    method: Method,
    translate: Translate,
}

const UNITS: [Unit; 46] = [
    activity::NEW_ACTIVITY_STUB,
    activity::NEW_UNTYPED_ACTIVITY_STUB,
    activity::EXECUTE_ACTIVITY,
    child::NEW_CHILD_WORKFLOW_STUB,
    child::NEW_UNTYPED_CHILD_WORKFLOW_STUB,
    child::EXECUTE_CHILD_WORKFLOW,
    external::NEW_EXTERNAL_WORKFLOW_STUB,
    external::NEW_UNTYPED_EXTERNAL_WORKFLOW_STUB,
    nexus::NEW_NEXUS_SERVICE_STUB,
    nexus::NEW_UNTYPED_NEXUS_SERVICE_STUB,
    nexus::EXECUTE_NEXUS_OPERATION,
    continue_as_new::NEW_CONTINUE_AS_NEW_STUB,
    continue_as_new::CONTINUE_AS_NEW,
    timer::TIMER,
    wait::AWAIT,
    wait::AWAIT_WITH_TIMEOUT,
    coroutine::ASYNC,
    coroutine::ASYNC_DETACHED,
    run_locked::RUN_LOCKED,
    side_effect::SIDE_EFFECT,
    uuid::UUID,
    uuid::UUID4,
    uuid::UUID7,
    version::GET_VERSION,
    register_signal::REGISTER_SIGNAL,
    register_query::REGISTER_QUERY,
    register_update::REGISTER_UPDATE,
    register_dynamic_signal::REGISTER_DYNAMIC_SIGNAL,
    register_dynamic_query::REGISTER_DYNAMIC_QUERY,
    register_dynamic_update::REGISTER_DYNAMIC_UPDATE,
    upsert::UPSERT_MEMO,
    upsert::UPSERT_SEARCH_ATTRIBUTES,
    upsert::UPSERT_TYPED_SEARCH_ATTRIBUTES,
    details::GET_CURRENT_DETAILS,
    details::SET_CURRENT_DETAILS,
    get_input::GET_INPUT,
    get_update_context::GET_UPDATE_CONTEXT,
    run_state::NOW,
    run_state::IS_REPLAYING,
    run_state::ALL_HANDLERS_FINISHED,
    run_state::GET_INSTANCE,
    context::GET_CURRENT_CONTEXT,
    context::GET_INFO,
    context::GET_LOGGER,
    unknown_value::GET_LAST_COMPLETION_RESULT,
    unknown_value::GET_STACK_TRACE,
];

pub fn methods() -> impl Iterator<Item = &'static Method> {
    UNITS.iter().map(|unit| &unit.method)
}

pub fn method(name: &str) -> Option<&'static Method> {
    methods().find(|method| method.name == name)
}

pub fn method_in_any_case(name: &str) -> Option<&'static Method> {
    methods().find(|method| method.name.eq_ignore_ascii_case(name))
}

pub fn translation(name: &str) -> Option<Translate> {
    UNITS.iter().find(|unit| unit.method.name == name).map(|unit| unit.translate)
}

pub fn covered() -> Vec<(&'static str, &'static str)> {
    methods().map(|method| (method.name, method.model)).collect()
}
