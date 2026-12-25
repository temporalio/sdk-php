use serde_json::{Value, json};
use std::process::Command;
use std::sync::OnceLock;

const PROJECT: &str = "tests/php/audit/values";

fn twa(arguments: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).output().unwrap();

    serde_json::from_slice(&output.stdout).unwrap()
}

fn class_report(class: &str) -> Value {
    static REPORT: OnceLock<Value> = OnceLock::new();
    let report = REPORT.get_or_init(|| twa(&["audit", PROJECT, "target/audit-values"]));

    report["classes"].as_array().unwrap().iter().find(|report| report["class"] == format!("Example\\Values\\{class}")).unwrap().clone()
}

fn verdict(class: &str, check: &str) -> Value {
    class_report(class)["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == check).unwrap()["verdict"].clone()
}

#[test]
fn nullable_object_result_without_a_value_can_be_an_object() {
    assert_eq!(verdict("ParcelResult", "StandardStarts_ship"), "possible");
}

#[test]
fn nullable_property_without_a_value_can_be_an_object() {
    assert_eq!(verdict("LabelResult", "StandardStarts_ship"), "possible");
}

#[test]
fn list_of_objects_without_a_value_can_have_an_element() {
    assert_eq!(verdict("TruckResult", "StandardStarts_ship"), "possible");
}

#[test]
fn nullable_start_argument_without_a_value_can_be_an_object() {
    assert_eq!(verdict("ParcelStart", "StandardStarts_ship"), "possible");
}

#[test]
fn nullable_start_argument_with_a_default_can_be_an_object() {
    assert_eq!(verdict("DefaultStart", "StandardStarts_ship"), "possible");
}

#[test]
fn nullable_signal_argument_without_a_value_can_be_an_object() {
    assert_eq!(verdict("ParcelSignal", "StandardStarts_ship"), "possible");
}

#[test]
fn nullable_update_argument_without_a_value_can_be_an_object() {
    assert_eq!(verdict("ParcelUpdate", "StandardStarts_ship"), "possible");
}

#[test]
fn world_names_the_result_without_a_value() {
    assert_eq!(class_report("ParcelResult")["world"]["unknown"], json!({ "results": ["parcel"] }));
}

#[test]
fn world_names_the_start_argument_without_a_value() {
    assert_eq!(class_report("ParcelStart")["world"]["unknown"], json!({ "arguments": ["parcel"] }));
}

#[test]
fn world_names_the_signal_argument_without_a_value() {
    assert_eq!(class_report("ParcelSignal")["world"]["unknown"], json!({ "signals": { "arrive": ["parcel"] } }));
}

#[test]
fn list_result_has_an_element_of_the_documented_type() {
    assert_eq!(class_report("TownsResult")["world"]["results"]["towns"], json!([[], ["a value that the model does not know"]]));
}

#[test]
fn enum_property_has_each_case() {
    assert_eq!(
        class_report("ApprovalResult")["world"]["results"]["approval"],
        json!([{ "stage": { "name": "Pending" } }, { "stage": { "name": "Approved" } }])
    );
}

#[test]
fn run_of_each_case_of_an_enum_property_can_finish() {
    assert_eq!(verdict("ApprovalResult", "StandardCanFinish"), "holds");
}

#[test]
fn small_object_has_each_combination_of_the_properties_that_the_code_reads() {
    assert_eq!(class_report("ClaimResult")["world"]["results"]["claim"].as_array().unwrap().len(), 8);
}

#[test]
fn nullable_object_start_argument_has_null_and_both_values_of_a_bool_property() {
    let claim = |is_open: bool| json!([{ "isOpen": is_open, "owner": null, "channels": [] }]);

    assert_eq!(class_report("ClaimStart")["world"]["arguments"], json!({ "Start0": [null], "Start1": claim(true), "Start2": claim(false) }));
}

#[test]
fn large_object_changes_one_property_at_a_time() {
    let permit = |paid: bool, signed: bool, stamped: bool, sent: bool| json!({ "isPaid": paid, "isSigned": signed, "isStamped": stamped, "isSent": sent });
    let expected = json!([
        permit(true, true, true, true),
        permit(false, true, true, true),
        permit(true, false, true, true),
        permit(true, true, false, true),
        permit(true, true, true, false)
    ]);

    assert_eq!(class_report("PermitResult")["world"]["results"]["permit"], expected);
}

#[test]
fn large_object_names_the_combinations_that_the_world_does_not_hold() {
    assert_eq!(class_report("PermitResult")["uncovered"], json!(["each combination of the properties of Example\\Values\\Permit"]));
}

#[test]
fn check_gives_each_case_of_an_enum_property() {
    let outcomes = twa(&["check", PROJECT, "Example\\Values\\StageResult", "target/check-values-approval"]);
    let finish = outcomes.as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardCanFinish").unwrap();

    assert_eq!(finish["verdict"], "holds");
}

#[test]
fn check_of_a_start_names_the_result_that_the_tool_chose() {
    std::fs::create_dir_all("target/check-values-failures").unwrap();
    std::fs::write("target/check-values-failures/options.json", r#"{"failures": {"permit": ["down"]}}"#).unwrap();
    let outcomes = twa(&["check", PROJECT, "Example\\Values\\PermitResult", "target/check-values-permit", "target/check-values-failures/options.json"]);
    let ship = outcomes.as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardStarts_ship").unwrap();
    let message = "No run starts ship with the values that the tool chose for the result of permit. Give the option \"results\", or run `twa audit`, which gives more values.";

    assert_eq!((&ship["verdict"], &ship["message"]), (&json!("undetermined"), &json!(message)));
}

#[test]
fn check_names_the_result_that_the_tool_chose() {
    let outcomes = twa(&["check", PROJECT, "Example\\Values\\OwnerResult", "target/check-values-owner"]);
    let finish = outcomes.as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardCanFinish").unwrap();
    let message = "No run of the workflow finishes with the values that the tool chose for the result of claim. Give the option \"results\", or run `twa audit`, which gives more values.";

    assert_eq!((&finish["verdict"], &finish["message"]), (&json!("undetermined"), &json!(message)));
}
