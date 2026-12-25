use super::method::Method;
use super::takes::Take;

pub(super) const METHODS: &[Method] =
    &[Method::object("Temporal\\Workflow\\TimerOptions::withSummary", "Temporal\\Workflow\\TimerOptions", &["summary"], || vec![Take::Parameter(1)])];
