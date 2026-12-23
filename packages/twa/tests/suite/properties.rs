use crate::support::{options, specification};
use serde_json::{Value, json};

fn verify(class: &str, settings: Value) -> Value {
    let report = specification(class, &options(settings)).check();

    report["status"].clone()
}

fn transfer(invariant: &str, lost_attempts: usize) -> Value {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "failures": { "withdraw": ["no funds"], "deposit": ["closed"] },
        "lostAttempts": lost_attempts,
        "invariants": { "Property": invariant }
    });

    verify("App\\MoneyTransferWorkflow", settings)
}

fn trip(invariant: &str, failures: Value) -> Value {
    let settings = json!({ "arguments": ["Anna"], "failures": failures, "invariants": { "Property": invariant } });

    verify("App\\TripBookingWorkflow", settings)
}

const NO_DEPOSIT_WITHOUT_WITHDRAWAL: &str = r#"Executed("deposit") > 0 => Executed("withdraw") > 0"#;
const WITHDRAWAL_RUNS_ONCE: &str = r#"Executed("withdraw") <= 1"#;
const MONEY_IS_NOT_LOST: &str = r#"Status = "failed" => Executed("withdraw") = Executed("deposit")"#;
const FAILED_TRIP_KEEPS_NO_HOTEL: &str = r#"Status = "failed" => Executed("bookHotel") = Executed("cancelHotel")"#;
const TRIP_REPORTS_ITS_OWN_FAILURE: &str = r#"Status = "failed" => Result.previous.message = "full""#;

#[test]
fn deposit_follows_the_withdrawal() {
    assert_eq!(transfer(NO_DEPOSIT_WITHOUT_WITHDRAWAL, 0), "ok");
}

#[test]
fn withdrawal_runs_once_without_lost_attempts() {
    assert_eq!(transfer(WITHDRAWAL_RUNS_ONCE, 0), "ok");
}

#[test]
fn lost_attempt_repeats_the_withdrawal() {
    assert_eq!(transfer(WITHDRAWAL_RUNS_ONCE, 1), "invariant");
}

#[test]
fn failed_deposit_loses_money() {
    assert_eq!(transfer(MONEY_IS_NOT_LOST, 0), "invariant");
}

#[test]
fn saga_cancels_the_hotel() {
    assert_eq!(trip(FAILED_TRIP_KEEPS_NO_HOTEL, json!({ "bookFlight": ["full"] })), "ok");
}

#[test]
fn saga_reports_the_original_failure() {
    assert_eq!(trip(TRIP_REPORTS_ITS_OWN_FAILURE, json!({ "bookFlight": ["full"] })), "ok");
}

#[test]
fn failed_compensation_hides_the_original_failure() {
    let failures = json!({ "bookFlight": ["full"], "cancelCar": ["busy"] });

    assert_eq!(trip(TRIP_REPORTS_ITS_OWN_FAILURE, failures), "invariant");
}

#[test]
fn failed_compensation_does_not_wait_for_the_other_one() {
    let failures = json!({ "bookFlight": ["full"], "cancelCar": ["busy"] });

    assert_eq!(trip(FAILED_TRIP_KEEPS_NO_HOTEL, failures), "invariant");
}

#[test]
fn transfer_finishes() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "properties": { "Finishes": r#"<>(Status = "completed")"# } });

    assert_eq!(verify("App\\MoneyTransferWorkflow", settings), "ok");
}

#[test]
fn signal_workflow_can_wait_forever() {
    let settings = json!({ "signals": { "addName": [["Ann"]], "exit": [[]] }, "properties": { "Finishes": r#"<>(Status = "completed")"# } });

    assert_eq!(verify("App\\SignalWorkflow", settings), "liveness");
}

#[test]
fn equal_exceptions_stop_the_check() {
    assert_eq!(verify("App\\Semantics\\EqualExceptionsWorkflow", json!({})), "error");
}

#[test]
fn numeric_text_key_stops_the_check() {
    assert_eq!(verify("App\\Semantics\\NumericKeyWorkflow", json!({ "arguments": ["1"] })), "error");
}

#[test]
fn changing_validator_stops_the_check() {
    assert_eq!(verify("App\\Semantics\\ChangingValidatorWorkflow", json!({ "updates": { "change": [[]] } })), "error");
}
