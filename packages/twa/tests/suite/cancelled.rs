use crate::audit::fake_checker;
use crate::support::OUT_OF_MEMORY;
use serde_json::{Value, json};
use std::process::Command;

const STAYS_OPEN: &str = "A run of the workflow does not finish when each signal and update of the world arrives.";

pub fn outcome(workflow: &str, check: &str) -> Value {
    outcome_with_path(workflow, check, &format!("target/cancelled/{workflow}-{check}"), &std::env::var("PATH").unwrap())
}

fn outcome_with_path(workflow: &str, check: &str, project: &str, path: &str) -> Value {
    std::fs::create_dir_all(format!("{project}/src")).unwrap();
    for file in ["composer.json".to_string(), format!("src/{workflow}.php")] {
        std::fs::copy(format!("tests/php/audit/cancelled/{file}"), format!("{project}/{file}")).unwrap();
    }
    let output =
        Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "--seconds", "600", project, &format!("{project}/out")]).env("PATH", path).output().unwrap();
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
fn check_that_a_limit_stops_after_a_cancellation_runs_again_with_one_event() {
    let project = "target/cancelled/limited";
    let bin = std::env::current_dir().unwrap().join(project).join("bin");
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let limit = format!("case \"$PWD\" in */AfterCancel*) if grep -q 'BatchSize == 2' Refund.tla; then {OUT_OF_MEMORY}; fi;; esac");
    fake_checker(&bin, &format!("#!/bin/sh\n{limit}\nexec '{}' \"$@\"\n", everystate.display()));

    let outcome = outcome_with_path("Refund", "StandardFinishesAfterCancel", project, &format!("{}:{path}", bin.display()));

    assert_eq!(outcome["verdict"], "holds");
    assert_eq!(outcome["message"], "This answer is for one event in a batch and maxOperations = 8.");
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
    assert_eq!(outcome("Approved", "StandardFinishes")["verdict"], "holds");
    assert_eq!(outcome("Approved", "StandardFinishesAfterCancel")["verdict"], "holds");
}
