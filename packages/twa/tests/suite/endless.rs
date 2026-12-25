use crate::cancelled::outcome;
use serde_json::{Value, json};

const ONLY_A_CANCELLATION: &str =
    "Only a cancellation request ends a run in which no operation fails. StandardFinishesAfterCancel tells whether each run ends after it.";
const STAYS_OPEN: &str = "A run of the workflow does not finish when each signal and update of the world arrives.";

fn finishes(workflow: &str) -> Value {
    outcome(workflow, "StandardFinishes")
}

#[test]
fn workflow_that_only_a_cancellation_ends_finishes() {
    let outcome = finishes("Subscription");

    assert_eq!(outcome["verdict"], "holds");
    assert_eq!(outcome["message"], ONLY_A_CANCELLATION);
    assert_eq!(outcome["trace"], json!([]));
}

#[test]
fn workflow_that_only_a_cancellation_ends_has_an_answer_after_the_cancellation() {
    let outcome = outcome("Subscription", "StandardFinishesAfterCancel");

    assert_eq!(outcome["verdict"], "holds");
    assert_eq!(outcome["assumptions"], json!(null));
}

#[test]
fn subscription_that_waits_in_a_cancelled_scope_is_violated() {
    assert_eq!(finishes("SuspendedSubscription")["verdict"], "violated");
    assert_eq!(outcome("SuspendedSubscription", "StandardFinishesAfterCancel")["verdict"], "violated");
}

#[test]
fn endless_run_beside_a_run_that_ends_is_violated() {
    let outcome = finishes("Trial");

    assert_eq!(outcome["verdict"], "violated");
    assert_eq!(outcome["message"], format!("{STAYS_OPEN} The run repeats timer in Trial.php:22 for ever. Only a cancellation ends it."));
}

#[test]
fn endless_workflow_that_no_message_wakes_after_a_signal_is_violated() {
    assert_eq!(finishes("ClosedSubscription")["verdict"], "violated");
}

#[test]
fn endless_workflow_that_goes_on_after_the_cancellation_is_violated() {
    assert_eq!(finishes("RestartedSubscription")["verdict"], "violated");
}
