mod always;
mod cancel;
mod catch;
mod deferred;
mod finally;
mod functions;
mod otherwise;
mod promise;
mod reject;
mod resolve;
mod then;

use super::method::Method;

pub(super) const METHODS: &[Method] = &[
    always::ALWAYS,
    cancel::CANCEL,
    catch::CATCH,
    deferred::DEFERRED,
    finally::FINALLY,
    functions::ALL,
    functions::ANY,
    functions::RACE,
    functions::REJECT,
    functions::RESOLVE,
    otherwise::OTHERWISE,
    promise::DEFERRED_PROMISE,
    reject::DEFERRED_REJECT,
    resolve::DEFERRED_RESOLVE,
    then::THEN,
];
