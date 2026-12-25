use super::Class::{Certain, Possible};
use super::Shape::{Application, Plain, Timeout};
use super::{Row, each};
use crate::sdk::Attempts;

const CODE: &str = "a child workflow that ends with it";
const RUN: &str = "workflowRunTimeout";

pub const ROWS: &[Row] = &[
    Row(Plain("TerminatedFailure"), each, Certain),
    Row(Plain("CanceledFailure"), each, Certain),
    Row(Application(false), each, Possible(CODE)),
    Row(Application(true), each, Possible(CODE)),
    Row(Plain("ActivityFailure"), each, Possible(CODE)),
    Row(Plain("ChildWorkflowFailure"), each, Possible(CODE)),
    Row(Plain("NexusOperationFailure"), each, Possible(CODE)),
    Row(Timeout(1), |limits| limits.get("workflowExecutionTimeout").is_some(), Certain),
    Row(Timeout(1), |limits| limits.get(RUN).is_some() && limits.attempts == Attempts::Unlimited, Possible("an end of the retries of the child workflow")),
    Row(Timeout(1), |limits| limits.get(RUN).is_some(), Certain),
];
