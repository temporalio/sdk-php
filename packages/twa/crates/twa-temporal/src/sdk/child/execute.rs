use crate::sdk::effects::answering;
use crate::sdk::method::Method;
use crate::sdk::operation::{Kind, Operation};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

const NAME: usize = 0;
const CANCELLATION: usize = 3;
const ID: usize = 4;
const RESULT: usize = 5;
const TIMEOUTS: &[&str] = &["workflowExecutionTimeout", "workflowRunTimeout"];

pub const EXECUTE_CHILD_WORKFLOW: Method = Method {
    operation: Some(|operands| Operation::named(Kind::ChildWorkflow, &operands[NAME])),
    ..Method::command("Temporal\\Workflow::executeChildWorkflow", |operands| answering("ExecuteChildWorkflow", operands.get(RESULT)))
        .takes(|| takes([Take::Parameter(0), Take::Parameter(1)], Take::Constant(Constant::Null), &Options::parameter(2), Take::Parameter(3)))
        .compares(&[NAME, CANCELLATION, ID])
};

pub(in crate::sdk) fn takes(call: [Take; 2], stub: Take, options: &Options, result: Take) -> Vec<Take> {
    let own = [
        stub,
        options.field(&["cancellationType"]),
        options.field(&["workflowId"]),
        result,
        options.field(&["parentClosePolicy"]),
        options.field(&["retryOptions", "maximumAttempts"]),
        options.field(&["retryOptions", "nonRetryableExceptions"]),
    ];

    call.into_iter().chain(own).chain(options.timeouts(TIMEOUTS)).collect()
}
