use serde_json::{Value, json};
use std::process::Command;

const STAYS_OPEN: &str = "A run of the workflow does not finish when each signal and update of the world arrives.";

pub fn outcome(workflow: &str, check: &str) -> Value {
    let project = format!("target/cancelled/{workflow}-{check}");
    std::fs::create_dir_all(format!("{project}/src")).unwrap();
    for file in ["composer.json".to_string(), format!("src/{workflow}.php")] {
        std::fs::copy(format!("tests/php/audit/cancelled/{file}"), format!("{project}/{file}")).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "--seconds", "600", &project, &format!("{project}/out")]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();

    report["classes"][0]["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == check).unwrap().clone()
}

#[test]
fn operation_of_a_cancelled_run_starts() {
    let outcome = outcome("Refund", "StandardStarts_refund");

    assert_eq!(outcome["verdict"], "holds");
    assert_eq!(outcome["message"], json!(null));
}

#[test]
fn operation_after_a_failure_in_a_cancelled_run_starts() {
    assert_eq!(outcome("Refund", "StandardStarts_notifySupport")["verdict"], "holds");
}

#[test]
fn operation_of_a_cancelled_run_starts_after_the_first_bound() {
    assert_eq!(outcome("Late", "StandardStarts_refund")["verdict"], "holds");
}

#[test]
fn operation_that_starts_in_no_world_is_violated_without_an_advice() {
    let outcome = outcome("Forgotten", "StandardStarts_refund");

    assert_eq!(outcome["verdict"], "violated");
    assert_eq!(outcome["message"], "No run starts refund.");
}

#[test]
fn run_that_stops_until_a_cancellation_is_violated() {
    let outcome = outcome("Stuck", "StandardFinishes");

    assert_eq!(outcome["verdict"], "violated");
    assert_eq!(outcome["message"], STAYS_OPEN);
}

#[test]
fn endless_workflow_with_a_run_that_stops_after_a_failure_is_violated() {
    let outcome = outcome("StuckSubscription", "StandardFinishes");

    assert_eq!(outcome["verdict"], "violated");
    assert_eq!(outcome["message"], STAYS_OPEN);
}

#[test]
fn bound_of_the_messages_does_not_bound_the_operations_after_a_cancellation() {
    assert_eq!(outcome("Approved", "StandardFinishes")["verdict"], "undetermined");
    assert_eq!(outcome("Approved", "StandardFinishesAfterCancel")["verdict"], "holds");
}
