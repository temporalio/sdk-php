use serde_json::{Value, json};
use std::process::Command;

fn outcome(class: &str, check: &str) -> Value {
    let output =
        Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "tests/php/audit/pairs", &format!("target/audit-pairs-{class}-{check}")]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let classes = report["classes"].as_array().unwrap();
    let outcomes = &classes.iter().find(|report| report["class"] == format!("Example\\Pairs\\{class}")).unwrap()["outcomes"];

    outcomes.as_array().unwrap().iter().find(|outcome| outcome["check"] == check).unwrap().clone()
}

fn open_operation(class: &str) -> (Value, Value, Value) {
    let outcome = outcome(class, "StandardNoOpenOperationAtTheEnd");

    (outcome["verdict"].clone(), outcome["message"].clone(), outcome["trace"][0]["events"][0]["arguments"].clone())
}

const MESSAGE: &str = "A run finishes with an open operation. The run needs a list with two elements or the integer 2 in an input.";

#[test]
fn audit_finds_an_open_operation_of_the_second_element_of_a_list() {
    assert_eq!(open_operation("Mailing"), (json!("violated"), json!(MESSAGE), json!([[1, 2]])));
}

#[test]
fn audit_finds_an_open_operation_of_the_second_round_of_a_loop() {
    assert_eq!(open_operation("Rounds"), (json!("violated"), json!(MESSAGE), json!([2])));
}

#[test]
fn audit_finds_an_open_operation_of_a_list_in_a_property_of_the_start_object() {
    let letter = json!({ "text": "text", "readers": ["readers", "readers2"] });

    assert_eq!(open_operation("Copies"), (json!("violated"), json!(MESSAGE), json!([letter])));
}

#[test]
fn audit_finds_an_open_operation_of_a_documented_list_in_an_object_result() {
    let outcome = outcome("RosterMailing", "StandardNoOpenOperationAtTheEnd");

    assert_eq!((&outcome["verdict"], &outcome["message"]), (&json!("violated"), &json!(MESSAGE)));
}

#[test]
fn audit_finds_an_open_operation_of_a_documented_list_result() {
    let outcome = outcome("ReaderMailing", "StandardNoOpenOperationAtTheEnd");

    assert_eq!((&outcome["verdict"], &outcome["message"]), (&json!("violated"), &json!(MESSAGE)));
}

#[test]
fn audit_finds_the_activity_after_a_signal_with_an_argument_that_the_tool_does_not_know() {
    assert_eq!(outcome("Approval", "StandardStarts_ship")["verdict"], json!("holds"));
}
