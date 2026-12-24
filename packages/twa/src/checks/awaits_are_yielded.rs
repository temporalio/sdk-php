use super::StandardCheck;
use crate::rules::{Check, Expression, Failure, Test};

const NAME: &str = "StandardAwaitsAreYielded";
const FORMULA: &str = "~(Status \\in {\"completed\", \"continued\"} /\\ \\E i \\in DOMAIN state.awaits : ~Runtime!IsYielded(state, state.awaits[i].promise))";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    exists: |facts| facts.awaits,
    checks: |_| {
        let failure = Failure::Message("A run finishes, but no code waits for the promise of Workflow::await() or Workflow::awaitWithTimeout().".into());
        vec![Check::standard(NAME, FORMULA.into(), false, true, failure, Test::never(Expression::Finished))]
    },
    ..StandardCheck::PLAIN
};
