use super::StandardCheck;
use crate::rules::{Check, Expression, Failure, Test};

pub const NAME: &str = "StandardNeverStops";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    exists: |facts| facts.only.is_some_and(|names| names.iter().any(|name| name == NAME)),
    checks: |facts| {
        let runs =
            if facts.chooses { "LET runs == Runtime!Runs(state, <<message>>) IN {runs[i] : i \\in DOMAIN runs}" } else { "{Runtime!Run(state, <<message>>)}" };
        let wakes =
            format!("\\E message \\in Signals \\cup Updates : \\E after \\in ({runs}) : after.status /= \"running\" \\/ Runtime!Replies(after) /= {{}}");
        let formula = format!("Status /= \"stuck\" /\\ (Status = \"running\" /\\ ~Cut(state) /\\ ~CanServe => {wakes})");
        vec![Check::standard(NAME, formula, false, true, Failure::Message("A run stops before its end.".into()), Test::never(Expression::Finished))]
    },
    ..StandardCheck::PLAIN
};
