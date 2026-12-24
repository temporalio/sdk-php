use crate::engines::checked;
use crate::support::{options, plain, project, replay, specification};
use serde_json::{Value, json};
use twa::oracle::{PATHS, explore};
use twa::{Project, Verdict};

fn check(class: &str, settings: Value, ends: Value) {
    check_ends(&format!("App\\Nexus\\{class}"), settings, ends);
}

pub fn check_ends(class: &str, settings: Value, ends: Value) {
    let options = options(settings);
    let graph = specification(class, &options).graph();
    let paths = graph.paths();
    replay(&paths, class, &options.arguments);
    let mut found: Vec<Value> = vec![];
    for path in &paths {
        let commands = path.last().unwrap().commands.iter().flat_map(|frame| frame.as_array().unwrap());
        let end = commands.filter(|command| command["command"] == "CompleteWorkflow").map(|command| plain(&command["result"])).next().unwrap_or(json!("open"));
        if !found.contains(&end) {
            found.push(end);
        }
    }
    found.sort_by_key(Value::to_string);
    let runs = explore(&Project::open(&project()).unwrap(), class, &options, PATHS).unwrap().paths;

    assert_eq!((json!(found), runs), (ends, paths.len()));
}

fn greeted() -> Value {
    json!({ "results": { "greet": ["Hi"] } })
}

#[test]
fn typed_call() {
    check("TypedNexusWorkflow", greeted(), json!(["Hi"]));
}

#[test]
fn untyped_call() {
    check("UntypedNexusWorkflow", greeted(), json!(["Hi"]));
}

#[test]
fn started_operation() {
    check("StartedNexusWorkflow", greeted(), json!([["token-1", "Hi"], [null, "Hi"]]));
}

#[test]
fn failed_operation() {
    check(
        "FailedNexusWorkflow",
        json!({ "results": { "greet": [] }, "failures": { "greet": [{ "class": "ApplicationFailure", "message": "down", "type": "", "nonRetryable": true }] } }),
        json!([
            ["result", "nexus operation completed unsuccessfully", "greetings", "GreetingService", "greet", "token-1", true, "down"],
            ["start", "nexus operation completed unsuccessfully", "greetings", "GreetingService", "greet", "", true, "down"]
        ]),
    );
}

#[test]
fn two_inputs() {
    check("TwoInputsNexusWorkflow", json!({}), json!(["A Nexus operation accepts at most one input, 2 given."]));
}

#[test]
fn no_endpoint() {
    check(
        "NoEndpointWorkflow",
        json!({}),
        json!([
            "Nexus stub for service 'GreetingService' has no endpoint set. Call NexusOperationOptions::withEndpoint('your-endpoint') before passing options to newNexusServiceStub() or newUntypedNexusServiceStub()."
        ]),
    );
}

#[test]
fn cancel_in_the_workflow_task_of_the_call() {
    check("UnscheduledNexusWorkflow", greeted(), json!(["canceled"]));
}

#[test]
fn cancellation_type_abandon() {
    check("AbandonWorkflow", greeted(), json!(["open", ["Hi"], ["nexus operation cancelled", true]]));
}

#[test]
fn cancellation_type_try_cancel() {
    check("TryCancelWorkflow", greeted(), json!([["Hi"], ["nexus operation cancelled", true]]));
}

#[test]
fn cancellation_type_wait_requested() {
    check("WaitRequestedWorkflow", greeted(), json!([["Hi"], ["nexus operation cancelled", true], ["nexus operation completed unsuccessfully", true]]));
}

#[test]
fn cancellation_type_wait_completed() {
    check("WaitCompletedWorkflow", greeted(), json!([["Hi"], ["nexus operation completed unsuccessfully", true]]));
}

#[test]
fn cancel_request_of_the_workflow() {
    let mut settings = greeted();
    settings["cancellable"] = json!(true);
    settings["batchSize"] = json!(2);

    check("TryCancelWorkflow", settings, json!([["Hi"], ["nexus operation cancelled", true], null]));
}

#[test]
fn abandon_in_a_cancelled_scope() {
    check("CancelledScopeWorkflow", greeted(), json!(["Attempt to send request to cancelled scope"]));
}

#[test]
fn handle_that_is_null() {
    check("NullHandleWorkflow", greeted(), json!([["Call to a member function getResult() on null", "Hi"]]));
}

#[test]
fn first_result_that_is_an_immutable_object() {
    check("FirstNexusWorkflow", json!({ "results": { "welcome": [{ "text": "Hi" }] } }), json!(["Hi"]));
}

#[test]
fn abandon_before_the_start_reply() {
    let rules = json!({ "Waits": { "reachable": { "equals": [{ "property": ["events"] }, { "value": ["timer"] }] } } });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Nexus\\AbandonedStartWorkflow", &json!({ "results": { "greet": ["Hi"] }, "rules": rules }), engine).unwrap();
        assert_eq!(outcomes[0].verdict, Verdict::Holds);
    }
}
