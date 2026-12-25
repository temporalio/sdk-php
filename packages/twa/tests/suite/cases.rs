use crate::rules::outcomes;
use crate::support::{options, project};
use serde_json::{Value, json};
use twa::{Cases, Error, Project};

const TUPLES: &str = "App\\ContinueAsNewWorkflow";
const REVISION: &str = "App\\MediaRevisionWorkflow";
const UPDATE: &str = "App\\UpdateWorkflow";

fn revision(rules: Value) -> Value {
    json!({ "arguments": ["A", "B", "ref", 10], "failures": { "release": ["closed"] }, "lostAttempts": 1, "rules": rules })
}

fn validates_once() -> Value {
    json!({ "condition": { "status": "failed" }, "then": { "equals": [{ "executed": "validate" }, { "value": 1 }] } })
}

fn tuples(rules: Value) -> Value {
    json!({ "arguments": { "last": [2, 2], "more": [1, 2] }, "rules": rules })
}

fn verdicts(class: &str, settings: Value) -> Vec<(String, bool)> {
    outcomes(class, settings).into_iter().map(|outcome| (outcome.check, outcome.passed)).collect()
}

fn refusal(class: &str, world: Value, given: Value) -> Option<Error> {
    let mut settings = world;
    settings["rules"] = json!({ "Ends": { "given": given, "eventually": "finished" } });

    Cases::convert(&Project::open(&project()).unwrap(), class, &options(settings)).err()
}

fn refused(reason: &str) -> Option<Error> {
    Some(Error::Project(reason.into()))
}

#[test]
fn rule_violated_in_the_world_holds_in_its_case() {
    let rules = json!({ "InWorld": { "when": validates_once() }, "InCase": { "given": { "lostAttempts": 0 }, "when": validates_once() } });

    let verdicts = verdicts(REVISION, revision(rules));

    assert_eq!(verdicts, [("InWorld".into(), false), ("InWorldApplies".into(), true), ("InCase".into(), true), ("InCaseApplies".into(), true)]);
}

#[test]
fn rules_with_different_cases_in_one_check() {
    let rules = json!({
        "Exact": { "given": { "lostAttempts": 0 }, "when": validates_once() },
        "Lossy": { "given": { "failures": { "release": ["closed"] } }, "when": validates_once() }
    });

    let verdicts = verdicts(REVISION, revision(rules));

    assert_eq!(verdicts, [("Exact".into(), true), ("ExactApplies".into(), true), ("Lossy".into(), false), ("LossyApplies".into(), true)]);
}

#[test]
fn case_keeps_the_failure_of_an_operation_with_an_unknown_result() {
    let world = json!({ "failures": { "load": ["closed"] }, "lostAttempts": 1 });

    assert_eq!(refusal("App\\Compatible\\UnknownResult", world, json!({ "lostAttempts": 0 })), None);
}

#[test]
fn case_with_one_tuple_does_not_reach_the_outcome_of_the_other() {
    let rules = json!({ "Continues": { "given": { "arguments": ["last"] }, "reachable": { "status": "continued" } } });

    let outcomes = outcomes(TUPLES, tuples(rules));

    assert_eq!((outcomes[0].passed, outcomes[0].message.as_deref()), (false, Some("The state of the rule Continues is not reachable.")));
}

#[test]
fn case_that_removes_the_condition() {
    let rule = json!({ "given": { "failures": { "release": [] } }, "when": { "condition": { "failed": "release" }, "then": { "status": "failed" } } });

    let outcomes = outcomes(REVISION, revision(json!({ "FailedRelease": rule })));

    assert_eq!(
        (outcomes[1].check.as_str(), outcomes[1].passed, outcomes[1].message.as_deref()),
        (
            "FailedReleaseApplies",
            false,
            Some(
                "The condition of the rule FailedRelease never holds: {\"failed\":\"release\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
            )
        )
    );
}

#[test]
fn trace_of_a_case_shows_its_tuple() {
    let rules = json!({ "NeverProcesses": { "given": { "arguments": ["more"] }, "never": { "started": "process" } } });

    let outcomes = outcomes(TUPLES, tuples(rules));

    assert_eq!((outcomes[0].passed, &outcomes[0].trace[0].events), (false, &json!([{ "event": "start", "arguments": "more" }])));
}

#[test]
fn unknown_tuple() {
    let error = refusal(TUPLES, tuples(json!({})), json!({ "arguments": ["first"] }));

    assert_eq!(error, refused("The world has no argument tuple first."));
}

#[test]
fn tuple_of_a_world_with_a_list() {
    let error = refusal(UPDATE, json!({}), json!({ "arguments": ["small"] }));

    assert_eq!(error, refused("The world has no argument tuple small."));
}

#[test]
fn case_without_a_tuple() {
    let error = refusal(TUPLES, tuples(json!({})), json!({ "arguments": [] }));

    assert_eq!(error, refused("The case of the rule Ends has no argument tuple."));
}

#[test]
fn case_adds_a_failure() {
    let error = refusal(REVISION, revision(json!({})), json!({ "failures": { "release": ["busy"] } }));

    assert_eq!(error, refused("The case of the rule Ends adds the failure busy of release."));
}

#[test]
fn case_adds_a_result() {
    let error = refusal(UPDATE, json!({ "updates": { "add": [[2]] }, "results": { "price": [3, 5] } }), json!({ "results": { "price": [7] } }));

    assert_eq!(error, refused("The case of the rule Ends adds the result 7 of price."));
}

#[test]
fn case_removes_each_result() {
    let error = refusal(UPDATE, json!({ "updates": { "add": [[2]] }, "results": { "price": [3, 5] } }), json!({ "results": { "price": [] } }));

    assert_eq!(error, refused("The case of the rule Ends removes each result of price."));
}

#[test]
fn case_removes_each_result_of_an_operation_that_can_fail() {
    let rules = json!({ "ReleaseFails": { "given": { "results": { "release": [] } }, "eventually": { "status": "failed" } } });

    let verdicts = verdicts(REVISION, revision(rules));

    assert_eq!(verdicts, [("ReleaseFails".into(), true)]);
}

#[test]
fn case_adds_a_signal() {
    let world = json!({ "arguments": ["B", 1], "signals": { "validate": [["A", "r", 5]] } });

    let error = refusal("App\\MediaBatchWorkflow", world, json!({ "signals": { "validate": [["A", "r", 6]] } }));

    assert_eq!(error, refused("The case of the rule Ends adds the signal validate."));
}

#[test]
fn case_adds_an_update() {
    let error = refusal(UPDATE, json!({ "updates": { "add": [[2]] } }), json!({ "updates": { "add": [[0]] } }));

    assert_eq!(error, refused("The case of the rule Ends adds the update add."));
}

#[test]
fn case_adds_the_cancellation() {
    let error = refusal(REVISION, revision(json!({})), json!({ "cancellable": true }));

    assert_eq!(error, refused("The case of the rule Ends adds the cancellation."));
}

#[test]
fn case_makes_max_messages_larger() {
    let error = refusal(REVISION, revision(json!({})), json!({ "maxMessages": 2 }));

    assert_eq!(error, refused("The case of the rule Ends makes maxMessages larger."));
}

#[test]
fn case_makes_batch_size_larger() {
    let error = refusal(REVISION, revision(json!({})), json!({ "batchSize": 2 }));

    assert_eq!(error, refused("The case of the rule Ends makes batchSize larger."));
}

#[test]
fn case_makes_lost_attempts_larger() {
    let error = refusal(REVISION, revision(json!({})), json!({ "lostAttempts": 2 }));

    assert_eq!(error, refused("The case of the rule Ends makes lostAttempts larger."));
}

#[test]
fn case_makes_max_operations_larger() {
    let mut world = revision(json!({}));
    world["maxOperations"] = json!(2);

    let error = refusal(REVISION, world, json!({ "maxOperations": 3 }));

    assert_eq!(error, refused("The case of the rule Ends makes maxOperations larger."));
}

#[test]
fn case_keeps_the_default_result() {
    let rules = json!({ "Ends": { "given": { "results": { "validate": [null] } }, "eventually": "finished" } });

    let verdicts = verdicts(REVISION, revision(rules));

    assert_eq!(verdicts, [("Ends".into(), true)]);
}

#[test]
fn case_without_the_handler_keeps_the_operations_of_the_world() {
    let rules = json!({ "NoPrice": { "given": { "updates": { "add": [] } }, "never": { "started": "price" } } });

    let verdicts = verdicts(UPDATE, json!({ "updates": { "add": [[2], [0]] }, "results": { "price": [3] }, "rules": rules }));

    assert_eq!(verdicts, [("NoPrice".into(), true)]);
}
