use crate::engines::checked;
use crate::support::{options, specification};
use serde_json::{Value, json};
use twa::Verdict;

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

fn progress(class: &str, settings: Value, kind: &str) {
    let changes = "\\A events \\in Runtime!Batches(state) : DeliveryProgress(Runtime!Run(state, events)) /= DeliveryProgress(state)";
    let losses = "\\A id \\in Runtime!Losable(state) : DeliveryProgress(Runtime!Lose(state, id, TRUE)) /= DeliveryProgress(state)";
    let is_absent = match kind {
        "due" => "Runtime!Due(state) = {}".to_string(),
        "lost" => "Runtime!Losable(state) = {}".to_string(),
        _ => format!("\\A events \\in Runtime!Batches(state) : ~Runtime!Holds(events, {{\"{kind}\"}})"),
    };
    let verdict = |formula: String| {
        let mut settings = settings.clone();
        settings["invariants"] = json!({ "Formula": formula });
        verify(class, settings)
    };

    assert_eq!(verdict(changes.into()), "ok", "{kind}");
    assert_eq!(verdict(losses.into()), "ok", "{kind}");
    assert!(["invariant", "invariant-init"].contains(&verdict(is_absent).as_str().unwrap()), "{kind}");
}

#[test]
fn delivery_of_each_kind_of_event_changes_the_progress() {
    let transfer = json!({ "arguments": ["A", "B", "ref", 10], "lostAttempts": 1, "failures": { "deposit": ["down"] } });
    let signals = json!({ "signals": { "addName": [["Ann"]], "exit": [[]] }, "cancellable": true, "maxMessages": 2, "batchSize": 2 });
    let updates = json!({ "updates": { "add": [[1]] }, "results": { "price": [1] }, "maxMessages": 2, "batchSize": 2 });

    progress("App\\MoneyTransferWorkflow", transfer.clone(), "start");
    progress("App\\MoneyTransferWorkflow", transfer.clone(), "reply");
    progress("App\\MoneyTransferWorkflow", transfer, "lost");
    progress("App\\SignalWorkflow", signals.clone(), "signal");
    progress("App\\SignalWorkflow", signals, "cancel");
    progress("App\\UpdateWorkflow", updates, "update");
    progress("App\\Nexus\\TryCancelWorkflow", json!({ "results": { "greet": ["Hi"] } }), "due");
}

#[test]
fn standard_finish_holds_for_a_result_with_two_kinds_of_values() {
    let settings = json!({ "standard": true, "arguments": ["Ann"], "results": { "Child": ["Kid"] }, "failures": { "Child": ["down"] } });
    let outcomes = checked("App\\UntypedParentWorkflow", &settings, "model").unwrap();
    let finishes = outcomes.iter().find(|outcome| outcome.check == "StandardFinishes").unwrap();

    assert_eq!(finishes.message, None);
    assert_eq!(finishes.verdict, Verdict::Holds);
}

#[test]
fn step_rule_is_violated_by_a_property_with_another_kind_of_value() {
    let step = json!({ "step": { "from": { "started": "pay" }, "to": { "completed": "pay" } } });
    let settings = json!({ "rules": { "Pays": step }, "failures": { "pay": ["down"] } });
    let outcomes = checked("App\\Semantics\\RetypedPropertyWorkflow", &settings, "model").unwrap();

    assert_eq!(outcomes[0].message.as_deref(), Some("The rule Pays is violated."));
    assert_eq!(outcomes[0].verdict, Verdict::Violated);
}
