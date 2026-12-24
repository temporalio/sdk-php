use super::arguments::Arguments;
use super::body::Found;
use super::file::Scan;
use super::{blocking_sleep, environment, input_output, network, object_identity, output, process, random_value, shared_state, wall_clock};

type Test = fn(&Scan, &Found, name: &str, Option<Arguments>) -> bool;
type MethodTest = fn(&Scan, &Found, class: &str, method: &str, Option<Arguments>) -> bool;

pub(super) struct Rule {
    pub(super) reason: &'static str,
    pub(super) families: &'static [&'static str],
    pub(super) functions: &'static [&'static str],
    pub(super) variables: &'static [&'static str],
    pub(super) instances: &'static [&'static str],
    pub(super) function: Option<Test>,
    pub(super) static_method: Option<MethodTest>,
    pub(super) instance: Option<Test>,
}

const RULES: [Rule; 10] = [
    random_value::RULE,
    wall_clock::RULE,
    blocking_sleep::RULE,
    process::RULE,
    environment::RULE,
    shared_state::RULE,
    input_output::RULE,
    network::RULE,
    output::RULE,
    object_identity::RULE,
];
const OUTSIDE_EFFECTS: [Rule; 6] = [blocking_sleep::RULE, input_output::RULE, network::RULE, process::RULE, output::RULE, shared_state::RULE];

impl Rule {
    pub(super) const NONE: Self =
        Self { reason: "", families: &[], functions: &[], variables: &[], instances: &[], function: None, static_method: None, instance: None };

    fn has(&self, function: &str) -> bool {
        self.functions.contains(&function) || self.families.iter().any(|prefix| function.starts_with(prefix))
    }
}

fn reason(rules: &[Rule], is_broken: impl Fn(&Rule) -> bool) -> Option<&'static str> {
    rules.iter().find(|rule| is_broken(rule)).map(|rule| rule.reason)
}

pub fn outside_effect(name: &str) -> Option<&'static str> {
    reason(&OUTSIDE_EFFECTS, |rule| rule.has(name))
}

pub(super) fn function_reason(scan: &Scan, found: &Found, name: &str, list: Option<Arguments>) -> Option<&'static str> {
    reason(&RULES, |rule| rule.has(name) || rule.function.is_some_and(|function| function(scan, found, name, list)))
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
