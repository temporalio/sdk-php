mod blocking_sleep;
mod client_in_workflow;
mod clock;
mod destructor;
mod dropped_promise;
mod environment;
mod handler_command;
mod input;
mod lost_message;
mod native_loop;
mod output;
mod process_end;
mod query_state;
mod random;
mod replay;
mod shared_state;
mod side_effect_command;
mod side_effect_failure;
mod side_effect_state;
mod stale_error;
mod stale_lock;
mod unbound_handler;
mod undeclared_input;
mod unused_generator;
mod validator_state;
mod version_not_awaited;

use crate::rule::Rule;

pub const RULES: &[&dyn Rule] = &[
    &undeclared_input::UndeclaredInput,
    &clock::Clock,
    &blocking_sleep::BlockingSleep,
    &random::Random,
    &input::Input,
    &native_loop::NativeLoop,
    &output::Output,
    &environment::Environment,
    &process_end::ProcessEnd,
    &shared_state::SharedState,
    &dropped_promise::DroppedPromise,
    &unused_generator::UnusedGenerator,
    &replay::Replay,
    &lost_message::LostMessage,
    &stale_lock::StaleLock,
    &stale_error::StaleError,
    &destructor::Destructor,
    &unbound_handler::UnboundHandler,
    &side_effect_state::SideEffectState,
    &side_effect_command::SideEffectCommand,
    &side_effect_failure::SideEffectFailure,
    &version_not_awaited::VersionNotAwaited,
    &query_state::QueryState,
    &validator_state::ValidatorState,
    &handler_command::HandlerCommand,
    &client_in_workflow::ClientInWorkflow,
];
