use crate::constructs::check_class;
use crate::support::{options, project};
use serde_json::{Value, json};
use twa::{Model, Project};

fn check(name: &str, settings: Value, distinct: usize, paths: usize) {
    check_class(&format!("App\\Products\\{name}Workflow"), settings, distinct, paths, &[]);
}

#[test]
fn yield_of_a_mutex_waits_for_the_unlock() {
    check("YieldedMutex", json!({ "results": { "prepare": [null] }, "signals": { "add": [[]] } }), 6, 2);
}

#[test]
fn continue_as_new_with_the_name_of_the_running_workflow_type() {
    check("OwnTypeName", json!({ "arguments": [1], "results": { "process": [null] } }), 3, 1);
}

#[test]
fn generator_method_that_calls_itself() {
    check("MovedDeadline", json!({ "signals": { "move": [[7], [9]] } }), 7, 3);
}

#[test]
fn method_that_gets_a_date_and_a_nullable_date() {
    let class = "App\\Products\\NullableDatesWorkflow";
    let model = Model::convert(&Project::open(&project()).unwrap(), class, &options(json!({}))).unwrap();
    let unknown = |name: &str| {
        format!(
            "The tool has no value for the argument ${name} of {class}::run() in NullableDatesWorkflow.php:16. It takes the argument as a value that the model does not know."
        )
    };

    assert_eq!(model.assumptions, [unknown("start"), unknown("end")]);
}

#[test]
fn method_that_returns_the_generator_of_another_method() {
    check("ChosenGenerator", json!({ "arguments": { "Long": [true], "Short": [false] } }), 5, 2);
}

#[test]
fn change_id_with_the_number_of_the_round() {
    check("NumberedVersion", json!({ "arguments": [2] }), 2, 1);
}

#[test]
fn constructor_that_gets_an_object_which_the_workflow_method_does_not_declare() {
    let reason = "The workflow method run() does not declare the argument $transfer of the constructor in InitOnlyWorkflow.php:17. The SDK decodes the argument without its type App\\Dto\\Transfer, so the constructor raises a TypeError.";
    let settings = json!({ "arguments": [{ "account": "a", "amount": 1, "note": null }] });

    check_class("App\\Products\\InitOnlyWorkflow", settings, 2, 1, &[reason]);
}

#[test]
fn constructor_that_gets_the_start_arguments_of_a_workflow_method_without_parameters() {
    check("InitScalar", json!({ "arguments": { "One": [1, "a"], "Two": [2, "b"] } }), 6, 2);
}
