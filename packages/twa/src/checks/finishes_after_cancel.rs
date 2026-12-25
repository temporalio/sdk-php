use super::StandardCheck;
use super::finishes::goal;
use crate::rules::{Check, Expression, Failure, Test};

pub const NAME: &str = "StandardFinishesAfterCancel";
pub const LOSES_COMPLETION: &str = "<>Runtime!LosesCompletion(state)";
pub const LOST_BY_THE_SDK: &str = "The cause is not in the workflow: its method ends, but the PHP SDK removes the completion when a cancellation request is in the same workflow task, and the run stays open.";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    exists: |facts| facts.cancellable,
    checks: |facts| {
        let failure = Failure::Message("A run of the workflow does not finish after a cancellation request.".into());
        let test = Test::LeadsTo(Expression::CancelRequested, Expression::Finished);
        vec![Check::standard(NAME, format!("state.cancelRequested ~> ({})", goal(facts)), true, true, failure, test)]
    },
    ..StandardCheck::PLAIN
};
