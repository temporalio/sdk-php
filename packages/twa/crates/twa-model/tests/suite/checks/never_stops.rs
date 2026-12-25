use super::kit::assert_verdict;
use twa_model::verdict::Verdict;

const ENDLESS: &str = "try { while (true) { yield Workflow::timer(1); } } finally { $done = true; }";
const STOPPED: &str = "try { yield Workflow::await(fn() => false); } finally { $done = true; }";

#[test]
fn a_run_that_only_a_cancellation_ends_finishes() {
    assert_verdict("endless", ENDLESS, "StandardFinishes", Verdict::Holds);
    assert_verdict("endless-can", ENDLESS, "StandardCanFinish", Verdict::Holds);
}

#[test]
fn a_run_that_stops_does_not_finish() {
    assert_verdict("stopped", STOPPED, "StandardFinishes", Verdict::Violated);
    assert_verdict("stopped-can", STOPPED, "StandardCanFinish", Verdict::Violated);
}
