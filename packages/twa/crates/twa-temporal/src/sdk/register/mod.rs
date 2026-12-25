pub mod handler;
mod query;
mod signal;
mod update;

use super::method::Method;

pub(super) const METHODS: &[Method] = &[
    query::REGISTER_DYNAMIC_QUERY,
    query::REGISTER_QUERY,
    signal::REGISTER_DYNAMIC_SIGNAL,
    signal::REGISTER_SIGNAL,
    update::REGISTER_DYNAMIC_UPDATE,
    update::REGISTER_UPDATE,
];
