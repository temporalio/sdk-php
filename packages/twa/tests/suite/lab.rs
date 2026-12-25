use crate::engines::checked;
use crate::history::{conform, fixture};
use crate::nexus::check_ends;
use crate::support::{options, specification};
use serde_json::{Value, json};
use twa::Verdict;

fn ends(class: &str, settings: Value, expected: Value) {
    check_ends(&format!("App\\Server\\{class}"), settings, expected);
}

fn conforms(class: &str, world: Value, name: &str, tasks: usize) {
    assert_eq!(conform(&format!("App\\Server\\{class}"), world, &fixture(name)), Ok(json!({ "conforms": true, "tasks": tasks })));
}

fn violated(class: &str, settings: Value) {
    for engine in ["model", "run"] {
        let outcomes = checked(&format!("App\\Server\\{class}"), &settings, engine).unwrap();
        assert_eq!(outcomes[0].verdict, Verdict::Violated, "{engine}");
    }
}

fn stubborn() -> Value {
    json!({ "results": { "Lab_StubbornChild": ["child result"] } })
}

#[test]
fn child_answers_its_cancellation_itself() {
    ends("CancelledChildWorkflow", stubborn(), json!(["ChildWorkflowFailure", "child result"]));
}

#[test]
fn child_that_ignores_its_cancellation_conforms() {
    conforms("CancelledChildWorkflow", stubborn(), "cancelled-child", 5);
}

#[test]
fn child_that_ignores_the_cancellation_of_its_parent_conforms() {
    conforms("CancelledParentWorkflow", json!({ "results": { "Lab_StubbornChild": ["child result"] }, "cancellable": true }), "cancelled-parent", 5);
}

#[test]
fn child_cancelled_in_its_first_workflow_task_gives_no_answer() {
    ends("CancelledNewChildWorkflow", stubborn(), json!(["open"]));
}

#[test]
fn child_cancelled_in_its_first_workflow_task_conforms() {
    conforms("CancelledNewChildWorkflow", stubborn(), "cancelled-new-child", 1);
}

#[test]
fn child_can_close_in_the_task_of_its_start() {
    ends("QuickChildWorkflow", json!({ "arguments": ["queue"], "results": { "Lab_ManualChild": ["child result"] } }), json!(["closed", "open"]));
}

#[test]
fn child_that_closes_in_the_task_of_its_start_conforms() {
    let world = json!({ "results": { "Lab_ManualChild": ["child result"] } });

    conforms("QuickChildWorkflow", world, "quick-child", 2);
}

fn existing_child() -> Value {
    json!({ "results": { "Lab_QuickChild": ["quick"] }, "failures": { "Lab_QuickChild": ["child workflow execution already started"] } })
}

#[test]
fn child_that_exists_does_not_start() {
    ends("FailedChildStartWorkflow", existing_child(), json!(["ChildWorkflowFailure", "quick"]));
}

#[test]
fn child_that_exists_conforms() {
    conforms("FailedChildStartWorkflow", existing_child(), "failed-child-start", 2);
}

#[test]
fn activity_that_loses_its_last_attempt_times_out() {
    let failure = json!({ "never": { "equals": [{ "result": [] }, { "value": "ActivityFailure" }] } });

    violated("LastAttemptWorkflow", json!({ "arguments": ["x"], "lostAttempts": 1, "rules": { "Failure": failure } }));
}

#[test]
fn activity_that_loses_its_last_attempt_conforms() {
    conforms("LastAttemptWorkflow", json!({ "lostAttempts": 1 }), "last-attempt", 2);
}

#[test]
fn last_lost_attempt_counts_as_an_execution() {
    let ran = json!({ "never": { "and": [{ "failed": "Lab.work" }, { "equals": [{ "executed": "Lab.work" }, { "value": 1 }] }] } });

    violated("LastAttemptWorkflow", json!({ "arguments": ["x"], "lostAttempts": 1, "rules": { "Ran": ran } }));
}

#[test]
fn cancelled_activity_can_execute() {
    let ran = json!({ "never": { "and": [{ "cancelled": "Lab.work" }, { "equals": [{ "executed": "Lab.work" }, { "value": 1 }] }] } });

    violated("CancelledWorkWorkflow", json!({ "arguments": ["x"], "lostAttempts": 1, "rules": { "Ran": ran } }));
}

#[test]
fn failure_of_a_local_activity_has_no_wrapper() {
    ends(
        "LocalFailureWorkflow",
        json!({ "failures": { "LabLocal.fail": [{ "class": "ApplicationFailure", "message": "down" }] } }),
        json!(["ApplicationFailure", "LabLocal.fail"]),
    );
}

#[test]
fn local_activity_can_execute_again() {
    let twice = json!({ "never": { "equals": [{ "executed": "LabLocal.fail" }, { "value": 2 }] } });

    violated("LocalFailureWorkflow", json!({ "lostAttempts": 1, "rules": { "Twice": twice } }));
}

#[test]
fn local_activity_has_a_batch_of_its_own() {
    let settings = json!({ "signals": { "note": [[]] }, "batchSize": 2 });
    ends("LocalAndSignalWorkflow", settings.clone(), json!([["LabLocal.fail", "note"], ["note", "LabLocal.fail"]]));

    let graph = specification("App\\Server\\LocalAndSignalWorkflow", &options(settings)).graph();
    let longest =
        graph.paths().into_iter().flatten().filter(|state| state.batch.iter().any(|event| event["event"] == "reply")).map(|state| state.batch.len()).max();

    assert_eq!(longest, Some(1));
}

#[test]
fn external_signal_can_fail() {
    let settings = json!({ "failures": { "note": ["unknown external workflow execution"] } });

    ends("MissingExternalWorkflow", settings, json!(["failed", "signalled"]));
}

#[test]
fn external_signal_that_fails_conforms() {
    conforms("MissingExternalWorkflow", json!({ "failures": { "note": ["unknown external workflow execution"] } }), "missing-external", 2);
}

#[test]
fn external_cancel_can_fail() {
    let settings = json!({ "failures": { "CancelExternalWorkflow": ["unknown external workflow execution"] } });

    ends("CancelledExternalWorkflow", settings, json!(["cancelled", "failed"]));
}

#[test]
fn updates_of_one_name_stay_together_in_one_batch() {
    let settings = json!({ "updates": { "first": [[]], "second": [[]] }, "maxMessages": 3, "batchSize": 4 });
    ends("UpdateOrderWorkflow", settings.clone(), json!([3]));

    let graph = specification("App\\Server\\UpdateOrderWorkflow", &options(settings)).graph();
    let name = |event: &Value| event["message"].as_object().and_then(|message| message.keys().next().cloned());
    let orders = graph.paths().into_iter().flatten().map(|state| state.batch.iter().filter_map(name).collect::<Vec<_>>());
    let split = orders.filter(|order| order.len() == 3 && order[0] == order[2] && order[0] != order[1]).count();

    assert_eq!(split, 0);
}
