use super::kit::{assert_verdict, outcomes};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardAwaitsAreYielded";

#[test]
fn an_await_without_a_yield_is_violated() {
    assert_verdict("await-dropped", "Workflow::await(fn() => false); yield Workflow::timer(1);", CHECK, Verdict::Violated);
}

#[test]
fn an_await_with_a_yield_holds() {
    assert_verdict("await-yielded", "yield Workflow::awaitWithTimeout(5, fn() => false);", CHECK, Verdict::Holds);
}

#[test]
fn a_workflow_without_an_await_has_no_check() {
    let outcomes = outcomes("await-absent", "yield Workflow::timer(1);");

    assert!(outcomes.iter().all(|outcome| outcome.check != CHECK));
}
