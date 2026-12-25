mod execute;
mod execute_operation;
mod handle;
mod options;
mod start;
mod stub;
mod validators;

use super::method::Method;

pub(super) use execute_operation::{EXECUTE_NEXUS_OPERATION, takes};

pub(super) const METHODS: &[Method] = &[
    execute::EXECUTE,
    EXECUTE_NEXUS_OPERATION,
    handle::GET_OPERATION_TOKEN,
    handle::GET_RESULT,
    options::GET_OPTIONS,
    start::START,
    stub::NEW_NEXUS_SERVICE_STUB,
    stub::NEW_UNTYPED_NEXUS_SERVICE_STUB,
    validators::NOT_RESERVED,
    validators::PRINTABLE,
];
