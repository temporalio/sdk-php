use crate::support::everystate::State;
use crate::support::{options, replay, specification};
use serde_json::{Value, json};
use std::process::Command;

fn sent(class: &str, settings: Value, command: &str) -> Vec<Vec<String>> {
    let class = format!("App\\OperationNames\\{class}");
    let options = options(settings);
    let specification = specification(&class, &options);
    let report = specification.check();
    assert_eq!(report["status"], "ok", "{report}");
    let graph = specification.graph();
    let paths = graph.paths();
    replay(&paths, &class, &options.arguments);

    let names = |path: &Vec<&State>| {
        let commands = path.iter().flat_map(|state| &state.commands).flat_map(|frame| frame.as_array().unwrap());
        commands.filter(|sent| sent["command"] == command).map(|sent| sent["name"].as_str().unwrap().to_string()).collect()
    };
    let mut found: Vec<Vec<String>> = paths.iter().map(names).collect();
    found.sort();
    found.dedup();

    found
}

#[test]
fn activity_name_from_a_loop() {
    assert_eq!(sent("LoopWorkflow", json!({}), "ExecuteActivity"), [["reserve", "charge"]]);
}

#[test]
fn local_activity_name_from_a_constant_list_of_steps() {
    assert_eq!(sent("StepsWorkflow", json!({}), "ExecuteLocalActivity"), [["reserve", "charge"]]);
}

#[test]
fn child_workflow_name_from_an_enum_value() {
    assert_eq!(sent("EnumWorkflow", json!({}), "ExecuteChildWorkflow"), [["FirstPart", "SecondPart", "SecondPart"]]);
}

#[test]
fn child_workflow_stub_with_a_name_from_a_property() {
    assert_eq!(sent("PropertyWorkflow", json!({}), "ExecuteChildWorkflow"), [["FirstPart", "SecondPart"]]);
}

#[test]
fn known_name_in_a_list_with_an_unknown_name() {
    assert_eq!(sent("PartlyKnownWorkflow", json!({}), "ExecuteActivity"), [["choose", "charge"]]);
}

#[test]
fn options_that_change_the_property_with_the_name_of_the_operation() {
    assert_eq!(sent("ChangedNameWorkflow", json!({}), "ExecuteActivity"), [["reserve", "charge"]]);
    assert_eq!(sent("ChangedNameWorkflow", json!({}), "ExecuteChildWorkflow"), [["FirstPart", "SecondPart"]]);
}

#[test]
fn signal_name_from_a_parameter() {
    assert_eq!(sent("ParameterWorkflow", json!({ "arguments": ["stop"] }), "SignalExternalWorkflow"), [["pause", "resume", "stop"]]);
}

#[test]
fn activity_names_from_a_list_that_the_run_fills() {
    assert_eq!(sent("UndoWorkflow", undo_settings(), "ExecuteActivity"), undone());
}

#[test]
fn activity_names_from_an_object_that_the_run_fills() {
    assert_eq!(sent("UndoObjectWorkflow", undo_settings(), "ExecuteActivity"), undone());
}

fn undo_settings() -> Value {
    json!({ "failures": { "charge": ["down"], "ship": ["down"] } })
}

fn undone() -> Vec<Vec<&'static str>> {
    vec![vec!["reserve", "charge", "release"], vec!["reserve", "charge", "ship"], vec!["reserve", "charge", "ship", "release", "refund"]]
}

#[test]
fn activity_names_from_properties_of_objects() {
    let settings = json!({ "failures": { "charge": ["down"] } });

    assert_eq!(sent("StepObjectsWorkflow", settings, "ExecuteActivity"), [vec!["reserve", "charge"], vec!["reserve", "charge", "refund"]]);
}

fn audit_of(class: &str) -> Value {
    let directory = format!("target/audit-names-{class}");
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "tests/php/audit/names", &directory]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let classes = report["classes"].as_array().unwrap();

    classes.iter().find(|report| report["class"] == format!("Example\\Names\\{class}")).unwrap().clone()
}

fn starts_of(report: &Value) -> Vec<(&str, &str)> {
    let outcomes = report["outcomes"].as_array().unwrap().iter();
    let texts = outcomes.map(|outcome| (outcome["check"].as_str().unwrap(), outcome["verdict"].as_str().unwrap()));

    texts.filter(|(check, _)| check.starts_with("StandardStarts_")).collect()
}

#[test]
fn unknown_activity_name_from_the_start_is_one_operation_that_can_fail() {
    let report = audit_of("StartName");

    assert_eq!(report["world"]["failures"], json!({ "some operation": [{}] }));
    assert_eq!(report["world"]["unknown"]["results"], json!(["some operation"]));
    assert_eq!(report["uncovered"], json!(["other strings"]));
    assert_eq!(starts_of(&report), []);
}

#[test]
fn unknown_activity_name_from_a_result_is_one_operation_that_can_fail() {
    let report = audit_of("ResultName");

    assert_eq!(report["world"]["failures"], json!({ "route": [{}], "some operation": [{}] }));
    assert_eq!(report["uncovered"], json!([]));
    assert_eq!(starts_of(&report), [("StandardStarts_route", "holds")]);
}

#[test]
fn unknown_child_workflow_name_is_one_operation_that_can_fail() {
    let report = audit_of("StartChild");

    assert_eq!(report["world"]["failures"], json!({ "some operation": [{}] }));
    assert_eq!(report["uncovered"], json!(["other strings"]));
}

#[test]
fn unknown_signal_name_is_not_covered() {
    assert_eq!(audit_of("StartSignal")["uncovered"], json!(["the name of the signal in StartSignal.php:18", "other strings"]));
}

#[test]
fn value_of_an_enum_argument_gives_the_name_of_each_case() {
    assert_eq!(starts_of(&audit_of("StartCase")), [("StandardStarts_pay", "holds"), ("StandardStarts_refuse", "holds")]);
}

#[test]
fn unknown_step_of_a_constant_list_gives_each_name_of_the_list() {
    let report = audit_of("StepOfAResult");
    let expected = [("StandardStarts_kind", "holds"), ("StandardStarts_charge", "possible"), ("StandardStarts_invoice", "possible")];

    assert_eq!(starts_of(&report), expected);
}

#[test]
fn name_for_a_callback_of_array_map_is_an_element() {
    assert_eq!(starts_of(&audit_of("Mapped")), [("StandardStarts_send_mail", "holds"), ("StandardStarts_send_text", "holds")]);
}

#[test]
fn name_that_grows_in_a_loop_is_not_a_finite_set() {
    let report = audit_of("Growing");

    assert_eq!(report["world"]["failures"], json!({ "step": [{}], "some operation": [{}] }));
    assert_eq!(starts_of(&report), [("StandardStarts_step", "holds")]);
}

#[test]
fn name_that_the_code_replaces_before_the_start_is_undetermined() {
    let report = audit_of("Replaced");
    let outcomes = report["outcomes"].as_array().unwrap();
    let old = outcomes.iter().find(|outcome| outcome["check"] == "StandardStarts_old").unwrap();

    assert_eq!(starts_of(&report), [("StandardStarts_old", "undetermined"), ("StandardStarts_new", "holds")]);
    assert_eq!(
        old["message"],
        "No run starts old. The code computes the name of the operation in Replaced.php:21. The tool found the name old in the code, but it does not know that a run must take this name."
    );
}
