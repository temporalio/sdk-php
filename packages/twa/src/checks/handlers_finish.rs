use super::StandardCheck;
use crate::rules::{Check, Expression, FINISHED, Failure, Test};

const NAME: &str = "StandardHandlersFinishAtTheEnd";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    assertion: Some("assertHandlersFinishAtTheEnd"),
    checks: |_| {
        let formula = format!("~(({FINISHED}) /\\ HandlersAreInterrupted(state))");
        let failure = Failure::Message("A run finishes while a handler is still running.".into());
        vec![Check::standard(NAME, formula, false, true, failure, Test::never_at_the_end(Expression::HandlerRunning))]
    },
    ..StandardCheck::PLAIN
};
