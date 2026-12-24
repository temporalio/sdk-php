use super::rule::Rule;

pub(super) const SLEEP: &str = "blocking sleep";

pub(super) const RULE: Rule = Rule { reason: SLEEP, functions: &["sleep", "usleep", "time_nanosleep", "time_sleep_until"], ..Rule::NONE };
