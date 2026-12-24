use crate::promises::check;
use crate::support::everystate::Specification;
use crate::support::{options, project};
use serde_json::json;
use twa::{Model, Project};

#[test]
fn callbacks_of_a_cancel() {
    for (has_reason, distinct, paths) in [(true, 2, 1), (false, 2, 1)] {
        check("App\\Scopes\\OnCancelWorkflow", json!({ "arguments": [has_reason] }), distinct, paths, &[]);
    }
}

#[test]
fn callback_of_a_cancel_starts_a_detached_scope() {
    check("App\\Scopes\\OnCancelCleanupWorkflow", json!({}), 11, 4, &[]);
}

#[test]
fn callback_of_a_cancel_that_throws() {
    let class = "App\\Scopes\\OnCancelRequestWorkflow";
    let model = Model::convert(&Project::open(&project()).unwrap(), class, &options(json!({}))).unwrap();
    let report = Specification::new(&model).check();
    assert_eq!(
        report["message"],
        concat!(
            "The first argument of Assert evaluated to FALSE; the second argument was:\n",
            "\"A callback of onCancel() throws an exception. The model does not know which code gets this exception. ",
            r#"To check this code, give the option \"engine\": \"run\".""#,
        )
    );
}

#[test]
fn cancel_of_a_detached_scope() {
    check("App\\Scopes\\DetachedScopeWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn cancel_of_a_finished_scope() {
    check("App\\Scopes\\FinishedScopeWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn cancel_of_a_scope_inside_itself() {
    check("App\\Scopes\\SelfCancelWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn nested_scopes() {
    check("App\\Scopes\\NestedScopesWorkflow", json!({}), 4, 1, &[]);
}

#[test]
fn scope_of_a_signal_handler() {
    check("App\\Scopes\\HandlerScopeWorkflow", json!({ "signals": { "work": [[]], "stop": [[]] }, "maxMessages": 2 }), 11, 5, &[]);
}

#[test]
fn detached_scope_in_a_cancelled_scope() {
    check("App\\Scopes\\DetachedInCancelledScopeWorkflow", json!({}), 14, 6, &[]);
}

#[test]
fn setters_of_a_saga_with_a_compensation_that_fails() {
    for (parallel, continues, distinct, paths) in [(false, false, 6, 3), (false, true, 8, 4), (true, false, 10, 6), (true, true, 10, 6)] {
        let settings = json!({ "arguments": [parallel, continues], "failures": { "a": ["down"], "b": ["down"] } });
        check("App\\Scopes\\SagaSettersWorkflow", settings, distinct, paths, &[]);
    }
}

#[test]
fn saga_of_a_cancelled_run() {
    check("App\\Scopes\\SagaOfCancelledRunWorkflow", json!({ "cancellable": true, "failures": { "b": ["down"] } }), 8, 4, &[]);
}

#[test]
fn order_of_the_coroutines_that_wait_for_a_mutex() {
    check("App\\Scopes\\MutexOrderWorkflow", json!({}), 5, 1, &[]);
}

#[test]
fn yield_of_a_mutex() {
    check("App\\Scopes\\MutexYieldWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn run_locked_with_a_failure_and_a_cancel() {
    for (cancels, distinct, paths) in [(false, 4, 2), (true, 2, 1)] {
        check("App\\Scopes\\RunLockedWorkflow", json!({ "arguments": [cancels], "failures": { "a": ["down"] } }), distinct, paths, &[]);
    }
}
