use super::{Facts, StandardCheck};
use crate::rules::{Check, Expression, Failure, Test};
use crate::tla;

pub const NAME: &str = "StandardCleanupRunsAfterCancel";

pub const CHECK: StandardCheck = StandardCheck { name: NAME, exists: |facts| facts.cancellable && !facts.cleanups.is_empty(), checks, ..StandardCheck::PLAIN };

fn checks(facts: &Facts) -> Vec<Check> {
    let calls: Vec<_> = facts.cleanups.iter().map(|call| tla::string(call)).collect();
    let formula =
        format!("~(Status \\in {{\"failed\", \"cancelled\"}} /\\ state.rejected \\in {{{}}} /\\ Result.message = Runtime!RejectedRequest)", calls.join(", "));
    let test = Test::never(Expression::And(vec![Expression::CancelRequested, Expression::Finished]));

    vec![Check::standard(NAME, formula, false, true, failure("a command"), test)]
}

pub fn failure(command: &str) -> Failure {
    Failure::Message(format!("A cancelled scope rejects {command}, and the workflow ends with this error. Start the cleanup in Workflow::asyncDetached()."))
}
