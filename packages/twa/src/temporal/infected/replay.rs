use super::Kind;
use super::row::{Row, row};
use crate::graph::Reason;
use crate::php::CleanWith::NotKnown;

pub const DIFFERENT_IN_A_REPLAY: Reason =
    "the answer is different in a replay: only a log can depend on it";

const ROW: Row = row("Temporal\\Workflow::isReplaying \
     Temporal\\Internal\\Workflow\\WorkflowContext::isReplaying \
     Temporal\\Worker\\Environment\\Environment::isReplaying")
.clean_with(NotKnown(DIFFERENT_IN_A_REPLAY));

pub fn infection_of_the_replay(function: &str) -> Option<(Kind, &'static Row)> {
    ROW.has(function).then_some((Kind::SharedState, &ROW))
}
