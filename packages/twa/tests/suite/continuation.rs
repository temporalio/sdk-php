use crate::engines::checked;
use crate::rules::verdicts;
use serde_json::{Value, json};
use twa::{Error, Verdict};

const CONTINUE: &str = "App\\ContinueAsNewWorkflow";

fn settings(arguments: Value, rules: Value) -> Value {
    json!({ "arguments": arguments, "rules": rules })
}

fn next_page() -> Value {
    let then = json!({ "and": [{ "equals": [{ "continuation": ["0"] }, { "value": 2 }] }, { "equals": [{ "continuation": ["1"] }, { "value": 2 }] }] });
    settings(json!([1, 2]), json!({ "NextPage": { "when": { "condition": { "status": "continued" }, "then": then } } }))
}

const NEXT_PAGE: [(&str, Verdict, bool, Option<&str>); 2] = [("NextPage", Verdict::Holds, true, None), ("NextPageApplies", Verdict::Holds, true, None)];

fn never_two() -> Value {
    settings(json!([1, 2]), json!({ "NeverTwo": { "never": { "equals": [{ "continuation": ["0"] }, { "value": 2 }] } } }))
}

fn witness(engine: &str) -> Value {
    json!([{
        "rule": "NeverTwo",
        "check": "NeverTwo",
        "passed": false,
        "verdict": "violated",
        "message": "The rule NeverTwo is violated.",
        "values": ["continuation.0 = 2"],
        "trace": [
            {
                "status": "running",
                "events": [{ "event": "start", "arguments": [1, 2] }],
                "commands": [
                    { "args": [1], "at": ["workflows/ContinueAsNewWorkflow.php:18"], "command": "ExecuteActivity", "id": 1, "name": "process", "wait": false },
                    { "command": "Ack" }
                ]
            },
            {
                "status": "continued",
                "events": [{ "event": "reply", "id": 1, "ok": true, "value": null }],
                "commands": [{ "args": [2, 2], "at": ["workflows/ContinueAsNewWorkflow.php:24"], "command": "ContinueAsNew", "id": 2, "name": "ContinueAsNew" }]
            }
        ],
        "engine": engine
    }])
}

fn path_error() -> Option<Error> {
    Some(Error::Project("The path of a continuation starts with the index of an argument.".into()))
}

fn refusal(path: Value) -> (Option<Error>, Option<Error>) {
    let settings = settings(json!([1, 2]), json!({ "Page": { "reachable": { "equals": [{ "continuation": path }, { "value": 2 }] } } }));

    (checked(CONTINUE, &settings, "model").err(), checked(CONTINUE, &settings, "run").err())
}

#[test]
fn continuation_argument_in_the_model() {
    assert_eq!(verdicts(&checked(CONTINUE, &next_page(), "model").unwrap()), NEXT_PAGE);
}

#[test]
fn continuation_argument_in_the_run_engine() {
    assert_eq!(verdicts(&checked(CONTINUE, &next_page(), "run").unwrap()), NEXT_PAGE);
}

#[test]
fn run_without_continue_as_new_has_no_continuation_argument() {
    let itself = json!({ "equals": [{ "continuation": ["0"] }, { "continuation": ["0"] }] });
    let settings = settings(json!([2, 2]), json!({ "Continues": { "reachable": itself } }));
    let unreachable = ("Continues", Verdict::Violated, false, Some("The state of the rule Continues is not reachable."));

    assert_eq!(
        (verdicts(&checked(CONTINUE, &settings, "model").unwrap()), verdicts(&checked(CONTINUE, &settings, "run").unwrap())),
        (vec![unreachable], vec![unreachable])
    );
}

#[test]
fn violated_continuation_rule_of_the_model_has_a_witness() {
    assert_eq!(serde_json::to_value(checked(CONTINUE, &never_two(), "model").unwrap()).unwrap(), witness("model"));
}

#[test]
fn violated_continuation_rule_of_the_run_engine_has_a_witness() {
    assert_eq!(serde_json::to_value(checked(CONTINUE, &never_two(), "run").unwrap()).unwrap(), witness("run"));
}

#[test]
fn empty_continuation_path() {
    assert_eq!(refusal(json!([])), (path_error(), path_error()));
}

#[test]
fn continuation_path_without_an_argument_index() {
    assert_eq!(refusal(json!(["page"])), (path_error(), path_error()));
}
