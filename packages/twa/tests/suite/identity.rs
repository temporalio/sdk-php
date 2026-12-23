use crate::engines::checked;
use crate::nexus::check_ends;
use serde_json::{Value, json};

fn check(class: &str, settings: Value) {
    check_ends(&format!("App\\Identity\\{class}"), settings, json!([["changed", "changed", true]]));
}

#[test]
fn two_yields_of_one_promise() {
    check("TwoYieldsWorkflow", json!({}));
}

#[test]
fn two_coroutines_that_read_one_promise() {
    check("TwoReadersWorkflow", json!({}));
}

#[test]
fn race_and_its_member() {
    check("RaceMemberWorkflow", json!({}));
}

#[test]
fn member_before_any() {
    check("MemberAnyWorkflow", json!({}));
}

#[test]
fn any_of_any_and_its_member() {
    check("NestedAnyWorkflow", json!({}));
}

#[test]
fn result_of_a_nexus_operation() {
    check("NexusResultWorkflow", json!({}));
}

#[test]
fn result_of_a_child_workflow() {
    check("ChildResultWorkflow", json!({}));
}

#[test]
fn callback_after_a_yield() {
    check_ends("App\\Identity\\CallbackAfterYieldWorkflow", json!({}), json!(["changed"]));
}

#[test]
fn callback_before_a_yield() {
    let settings =
        json!({ "rules": { "Ends": { "always": { "implies": [{ "status": "completed" }, { "equals": [{ "result": [] }, { "value": "account" }] }] } } } });
    let message = |engine: &str| checked("App\\Identity\\CallbackBeforeYieldWorkflow", &settings, engine).unwrap().remove(0).message;

    assert_eq!(message("run"), None);
    assert_eq!(
        message("model"),
        Some("The check Ends of the rule Ends stops with an error: The model does not give the object of a promise to a callback before the first yield of the promise. To check this code, give the option \"engine\": \"run\".".into())
    );
}

#[test]
fn any_and_its_members() {
    check_ends("App\\Identity\\AnyMemberWorkflow", json!({}), json!([["account", "changed", false, true], ["changed", "account", true, false]]));
}
