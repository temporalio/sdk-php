mod cancel;
mod execution;
mod signal;
mod stub;

use super::method::Method;

pub(super) use signal::SIGNAL;

pub(super) const METHODS: &[Method] =
    &[cancel::CANCEL, execution::GET_EXECUTION, SIGNAL, stub::NEW_EXTERNAL_WORKFLOW_STUB, stub::NEW_UNTYPED_EXTERNAL_WORKFLOW_STUB];
