use super::StandardCheck;
use crate::rules::{Check, Expression, Failure, Test};

pub const NAME: &str = "StandardNoPhpError";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    assertion: Some("assertNoPhpError"),
    checks: |_| {
        let failure = Failure::Message("PHP raises an error in the workflow code.".into());
        let test = Test::never(Expression::Or(vec![Expression::Status("stuck".into()), Expression::PhpError]));
        vec![Check::standard(NAME, "Status /= \"stuck\" /\\ state.phpError = Null".into(), false, true, failure, test)]
    },
    ..StandardCheck::PLAIN
};
