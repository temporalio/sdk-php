use crate::graph::Reason;
use crate::temporal::infected::DIFFERENT_IN_A_REPLAY;

const IS_REPLAYING: &str = "go.temporal.io/sdk/workflow.IsReplaying";

pub fn reason_not_known(function: &str) -> Option<Reason> {
    (function == IS_REPLAYING).then_some(DIFFERENT_IN_A_REPLAY)
}
