mod all_handlers_finished;
mod async_;
mod async_detached;
mod await_;
mod await_with_timeout;
mod continue_as_new;
mod continue_as_new_stub;
mod current_context;
mod details;
mod get_info;
mod get_input;
mod get_instance;
mod get_logger;
mod get_version;
mod header;
mod is_replaying;
mod last_completion_result;
mod now;
mod side_effect;
mod stack_trace;
mod timer;
mod update_context;
mod upsert;
mod uuid;

use super::method::Method;

pub(super) use continue_as_new::CONTINUE_AS_NEW;
pub use is_replaying::NAME as IS_REPLAYING;
pub use side_effect::NAME as SIDE_EFFECT;

pub(super) const METHODS: &[Method] = &[
    all_handlers_finished::ALL_HANDLERS_FINISHED,
    async_::ASYNC,
    async_detached::ASYNC_DETACHED,
    await_::AWAIT,
    await_with_timeout::AWAIT_WITH_TIMEOUT,
    CONTINUE_AS_NEW,
    continue_as_new_stub::NEW_CONTINUE_AS_NEW_STUB,
    current_context::GET_CURRENT_CONTEXT,
    details::GET_CURRENT_DETAILS,
    details::SET_CURRENT_DETAILS,
    get_info::GET_INFO,
    get_input::GET_INPUT,
    get_instance::GET_INSTANCE,
    get_logger::GET_LOGGER,
    get_version::GET_VERSION,
    header::GET_HEADER,
    header::GET_VALUE,
    header::IS_EMPTY,
    is_replaying::IS_REPLAYING,
    last_completion_result::GET_LAST_COMPLETION_RESULT,
    now::NOW,
    side_effect::SIDE_EFFECT,
    stack_trace::GET_STACK_TRACE,
    timer::TIMER,
    update_context::GET_UPDATE_CONTEXT,
    update_context::GET_UPDATE_ID,
    upsert::UPSERT_MEMO,
    upsert::UPSERT_SEARCH_ATTRIBUTES,
    upsert::UPSERT_TYPED_SEARCH_ATTRIBUTES,
    uuid::UUID,
    uuid::UUID4,
    uuid::UUID7,
];
