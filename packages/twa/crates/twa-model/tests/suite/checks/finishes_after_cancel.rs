use super::kit::{assert_verdict, one, outcomes, outcomes_in_pairs};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardFinishesAfterCancel";
const LOST: &str = "The cause is not in the workflow: its method ends, but the PHP SDK removes the completion when a cancellation request is in the same workflow task, and the run stays open.";

#[test]
fn a_loop_that_catches_the_cancellation_is_violated() {
    let body = "while (true) { try { yield Workflow::await(fn() => false); } catch (CanceledFailure) { yield Workflow::asyncDetached(static function () { yield Workflow::timer(1); }); } }";

    assert_verdict("cancel-caught", body, CHECK, Verdict::Violated);
}

#[test]
fn a_loop_outside_of_the_catch_holds() {
    assert_verdict("cancel-ends", "try { while (true) { yield Workflow::timer(1); } } finally { $done = true; }", CHECK, Verdict::Holds);
}

#[test]
fn a_workflow_that_handles_no_cancellation_has_no_check() {
    let body = "try { yield Workflow::executeActivity('greet'); } catch (\\LogicException) { }";

    assert!(outcomes("cancel-absent", body).iter().all(|outcome| outcome.check != CHECK));
}

#[test]
fn a_completion_that_the_sdk_loses_is_named() {
    let body = "try { yield Promise::reject(new \\RuntimeException('no')); } catch (\\Throwable $error) { return 2; }";
    let outcome = one(&outcomes_in_pairs("cancel-lost", body), CHECK);

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, [LOST]);
}

#[test]
fn a_run_that_waits_after_the_cancellation_is_not_lost_by_the_sdk() {
    let body = "try { yield Workflow::executeActivity('pay'); } catch (\\Temporal\\Exception\\Failure\\CanceledFailure $error) { yield Workflow::asyncDetached(fn() => yield Workflow::await(fn() => false)); } return 1;";
    let outcome = one(&outcomes_in_pairs("cancel-waits", body), CHECK);

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert!(outcome.reasons.is_empty(), "{outcome:?}");
}

#[test]
fn a_completion_that_needs_a_ready_value_is_possible() {
    let body = "try { yield (new \\Missing())->pay(); } catch (\\Throwable $error) { return 2; } return 1;";
    let outcome = one(&outcomes_in_pairs("cancel-ready", body), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["the unknown value that the code waits for at src/Flow.php:41 in run is ready", LOST]);
}
