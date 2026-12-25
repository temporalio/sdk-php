use super::StandardCheck;
use crate::rules::{Check, Expression, FINISHED, Failure, Test};

const NAME: &str = "StandardCompensationsAllStart";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    exists: |facts| facts.compensates,
    checks: |_| {
        let failure =
            Failure::Message("A compensation fails, and the Saga does not start the compensations after it. Call Saga::setContinueWithError(true).".into());
        vec![Check::standard(NAME, format!("~({FINISHED} /\\ state.uncompensated)"), false, true, failure, Test::never(Expression::Finished))]
    },
    ..StandardCheck::PLAIN
};
