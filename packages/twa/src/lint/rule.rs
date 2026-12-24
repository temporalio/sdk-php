use super::arguments::Arguments;
use super::body::Found;
use super::file::Scan;
use super::{environment, input_output, output, random_value, shared_state, wall_clock};
use crate::php::{INPUT_OUTPUT, NETWORK, OUTPUT, PROCESS, SHARED_STATE, SLEEP, facts};

type Test = fn(&Scan, &Found, name: &str, Option<Arguments>) -> bool;
type MethodTest = fn(&Scan, &Found, class: &str, method: &str, Option<Arguments>) -> bool;

pub(super) struct Rule {
    pub(super) reason: &'static str,
    pub(super) variables: &'static [&'static str],
    pub(super) instances: &'static [&'static str],
    pub(super) function: Option<Test>,
    pub(super) static_method: Option<MethodTest>,
    pub(super) instance: Option<Test>,
}

const RULES: [Rule; 6] = [random_value::RULE, wall_clock::RULE, environment::RULE, shared_state::RULE, input_output::RULE, output::RULE];
const OUTSIDE_EFFECTS: [&str; 6] = [SLEEP, INPUT_OUTPUT, NETWORK, PROCESS, OUTPUT, SHARED_STATE];

impl Rule {
    pub(super) const NONE: Self = Self { reason: "", variables: &[], instances: &[], function: None, static_method: None, instance: None };
}

fn reason(rules: &[Rule], is_broken: impl Fn(&Rule) -> bool) -> Option<&'static str> {
    rules.iter().find(|rule| is_broken(rule)).map(|rule| rule.reason)
}

pub fn outside_effect(name: &str) -> Option<&'static str> {
    facts(name).effect().filter(|reason| OUTSIDE_EFFECTS.contains(reason))
}

pub(super) fn function_reason(scan: &Scan, found: &Found, name: &str, list: Option<Arguments>) -> Option<&'static str> {
    reason(&RULES, |rule| rule.function.is_some_and(|function| function(scan, found, name, list))).or_else(|| facts(name).effect())
}

pub(super) fn static_reason(scan: &Scan, found: &Found, class: &str, method: &str, list: Option<Arguments>) -> Option<&'static str> {
    let (class, method) = (class.to_ascii_lowercase(), method.to_ascii_lowercase());

    reason(&RULES, |rule| rule.static_method.is_some_and(|static_method| static_method(scan, found, &class, &method, list)))
}

pub(super) fn instance_reason(scan: &Scan, found: &Found, class: &str, list: Option<Arguments>) -> Option<&'static str> {
    let class = class.to_ascii_lowercase();

    reason(&RULES, |rule| rule.instances.contains(&class.as_str()) || rule.instance.is_some_and(|instance| instance(scan, found, &class, list)))
}

pub(super) fn variable_reason(name: &[u8]) -> Option<&'static str> {
    reason(&RULES, |rule| rule.variables.iter().any(|variable| variable.as_bytes() == name))
}
