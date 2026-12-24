use super::arguments::{Arguments, argument};
use super::body::Found;
use super::file::Scan;
use super::rule::Rule;

pub(super) const OUTPUT: &str = "output";

pub(super) const RULE: Rule = Rule {
    reason: OUTPUT,
    functions: &["printf", "vprintf", "var_dump", "error_log", "syslog", "openlog", "closelog"],
    function: Some(function),
    ..Rule::NONE
};

fn function(_scan: &Scan, _found: &Found, name: &str, list: Option<Arguments>) -> bool {
    matches!(name, "print_r" | "var_export") && argument(list, 1, b"return").is_none_or(|value| value.is_false())
}
