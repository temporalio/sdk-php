use super::StandardCheck;
use crate::rules::{Check, Expression, FINISHED, Failure, LEFT_OPEN, Test, exists};

const NAME: &str = "StandardNoOpenOperationAtTheEnd";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    assertion: Some("assertNoOpenOperationAtTheEnd"),
    checks: |_| {
        let failure = Failure::Message("A run finishes with an open operation.".into());
        vec![Check::standard(
            NAME,
            format!("~(({FINISHED}) /\\ {})", exists(LEFT_OPEN)),
            false,
            true,
            failure,
            Test::never_at_the_end(Expression::OpenOperation),
        )]
    },
    ..StandardCheck::PLAIN
};
