mod absent;
mod execute;
mod execution;
mod options;
mod result;
mod signal;
mod start;
mod stub;
mod untyped;
mod workflow_type;

use super::method::Method;

pub(super) use absent::ABSENT_METHOD;
pub(super) use execute::{EXECUTE_CHILD_WORKFLOW, takes};
pub(super) use signal::SIGNAL;

pub(super) const METHODS: &[Method] = &[
    ABSENT_METHOD,
    EXECUTE_CHILD_WORKFLOW,
    execution::GET_EXECUTION,
    options::GET_OPTIONS,
    result::GET_RESULT,
    SIGNAL,
    start::START,
    stub::CHILD_STUB,
    stub::NEW_CHILD_WORKFLOW_STUB,
    stub::NEW_UNTYPED_CHILD_WORKFLOW_STUB,
    untyped::EXECUTE,
    workflow_type::GET_CHILD_WORKFLOW_TYPE,
];
