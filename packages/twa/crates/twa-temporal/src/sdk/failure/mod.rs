mod application_failure;
mod canceled_failure;
mod getters;

use super::method::Method;

pub(super) use getters::GETTERS;

pub(super) const METHODS: &[Method] = &[application_failure::APPLICATION_FAILURE, canceled_failure::CANCELED_FAILURE];
