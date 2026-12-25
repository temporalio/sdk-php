use super::kit::{assert_verdict, outcomes};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardCompensationsAllStart";
const ONCE: &str = "ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))";

fn saga(settings: &str, count: usize) -> String {
    let compensation = format!("$saga->addCompensation(static fn() => yield Workflow::executeActivity('cancel', [], {ONCE}));").repeat(count);

    format!("$saga = new Saga(); {settings} {compensation} yield $saga->compensate();")
}

#[test]
fn a_failure_stops_the_other_compensations() {
    assert_verdict("saga-stops", &saga("", 2), CHECK, Verdict::Violated);
}

#[test]
fn a_failure_of_the_only_compensation_stops_nothing() {
    assert_verdict("saga-one", &saga("", 1), CHECK, Verdict::Holds);
}

#[test]
fn a_saga_that_continues_starts_each_compensation() {
    assert_verdict("saga-continues", &saga("$saga->setContinueWithError(true);", 2), CHECK, Verdict::Holds);
}

#[test]
fn a_parallel_saga_starts_each_compensation() {
    assert_verdict("saga-parallel", &saga("$saga->setParallelCompensation(true);", 2), CHECK, Verdict::Holds);
}

#[test]
fn a_workflow_without_a_saga_has_no_check() {
    assert!(outcomes("saga-absent", "yield Workflow::timer(1);").iter().all(|outcome| outcome.check != CHECK));
}
