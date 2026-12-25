use crate::engines::{checked, compare};
use crate::support::everystate::State;
use crate::support::{options, project, replay, specification};
use serde_json::{Value, json};
use twa::{Model, Project, Verdict};

fn typed(state: &State) -> State {
    let answer = |event: &Value| {
        let (_, text) = event["condition"].as_str()?.split_once("getType() === '")?;
        (event["answer"] == true).then(|| text.trim_end_matches('\'').to_string())
    };
    let name = state.batch.iter().find_map(answer);
    let has_details =
        state.batch.iter().any(|event| event["answer"] == true && event["condition"].as_str().is_some_and(|text| text.contains("Details()->count() > 0")));
    let mut batch = state.batch.clone();
    for cause in batch.iter_mut().filter_map(|event| event.pointer_mut("/error/0/previous")).filter(|cause| cause.is_object()) {
        if let Some(name) = &name {
            cause["type"] = json!(name);
        }
        if has_details {
            cause["details"] = json!(["detail"]);
        }
    }

    State { batch, commands: state.commands.clone() }
}

fn shown(command: &Value) -> String {
    match (&command["result"], &command["failure"]) {
        (Value::Null, Value::Null) => "null".to_string(),
        (Value::Null, failure) => format!("{} {}", failure["class"].as_str().unwrap(), failure["message"]),
        (Value::String(text), _) => text.clone(),
        (result, _) => result.to_string(),
    }
}

fn commands(name: &str, settings: Value) -> Vec<Vec<Value>> {
    let class = format!("App\\Failures\\{name}Workflow");
    let options = options(settings);
    let graph = specification(&class, &options).graph();
    let paths = graph.paths();
    let replayed: Vec<Vec<State>> = paths.iter().map(|path| path.iter().map(|state| typed(state)).collect()).collect();
    replay(&replayed.iter().map(|path| path.iter().collect()).collect::<Vec<_>>(), &class, &options.arguments);

    paths.iter().map(|path| path.iter().flat_map(|state| &state.commands).flat_map(|frame| frame.as_array().unwrap().clone()).collect()).collect()
}

fn results(name: &str, settings: Value) -> Vec<String> {
    let is_end = |command: &&Value| ["CompleteWorkflow", "Panic"].contains(&command["command"].as_str().unwrap());
    let paths = commands(name, settings);

    sorted(paths.iter().map(|path| shown(path.iter().rfind(is_end).unwrap())).collect())
}

fn failed_commands(name: &str, settings: Value) -> Vec<String> {
    let paths = commands(name, settings);
    let failed = paths.iter().flatten().filter(|command| !command["failure"].is_null());

    sorted(failed.map(|command| format!("{}: {}", command["command"].as_str().unwrap(), shown(command))).collect())
}

fn sorted(mut results: Vec<String>) -> Vec<String> {
    results.sort();
    results.dedup();

    results
}

fn failures(operation: &str) -> Value {
    json!({ "results": { operation: ["done"] }, "failures": { operation: [{}] } })
}

#[test]
fn kind_of_an_activity_failure() {
    assert_eq!(results("ActivityKind", failures("pay")), ["declined", "done", "other", "timeout"]);
}

#[test]
fn run_timeout_of_the_client_ends_the_retries() {
    assert_eq!(results("RetriesWithoutEnd", failures("pay")), ["done", "final", "other", "retryable", "timeout"]);
}

#[test]
fn each_timeout_that_the_options_set() {
    let expected = ["done", "heartbeat", "other", "schedule to close", "schedule to start", "start to close"];

    assert_eq!(results("TimeoutType", failures("pay")), expected);
}

#[test]
fn reads_of_one_failure_agree() {
    assert_eq!(results("SameAnswer", failures("pay")), ["application other application", "done", "other other other", "timeout timeout other"]);
}

#[test]
fn details_of_an_activity_failure() {
    assert_eq!(results("ActivityDetails", failures("pay")), ["done", "pay payment"]);
}

#[test]
fn retryable_and_final_application_failure() {
    assert_eq!(results("RetryableKind", failures("pay")), ["done", "final", "other", "retryable"]);
}

#[test]
fn getter_of_another_class_is_a_php_error() {
    let undefined = r#"Error "Call to undefined method Temporal\\Exception\\Failure\\TimeoutFailure::getType()""#;

    assert_eq!(results("UncheckedGetter", failures("pay")), [undefined, "declined", "done", "other"]);
}

#[test]
fn reads_of_one_type_agree() {
    assert_eq!(results("SameType", failures("pay")), ["declined declined", "done", "failed failed", "other"]);
}

#[test]
fn cause_of_a_cause() {
    assert_eq!(results("RootCause", failures("pay")), ["1", "2", "done"]);
}

#[test]
fn kind_in_a_callback() {
    assert_eq!(results("KindInCallback", failures("pay")), ["done", "other", "timeout"]);
}

#[test]
fn kind_in_a_helper() {
    assert_eq!(results("KindInHelper", failures("pay")), ["done", "other", "timeout"]);
}

#[test]
fn kind_of_a_child_failure() {
    assert_eq!(
        results("ChildKind", failures("ShipmentWorkflow")),
        [
            "ShipmentWorkflow activity",
            "ShipmentWorkflow application",
            "ShipmentWorkflow canceled",
            "ShipmentWorkflow child",
            "ShipmentWorkflow nexus",
            "ShipmentWorkflow terminated",
            "ShipmentWorkflow timeout",
            "done",
        ]
    );
}

#[test]
fn child_without_a_timeout_does_not_time_out() {
    assert_eq!(results("ChildWithoutTimeout", failures("ShipmentWorkflow")), ["done", "other"]);
}

#[test]
fn child_that_throws_a_timeout_again() {
    let mut settings = failures("ShipmentWorkflow");
    settings["failures"] = json!({ "ShipmentWorkflow": [{ "class": "TimeoutFailure" }] });

    assert_eq!(results("ChildWithoutTimeout", settings), ["done", "timeout"]);
}

#[test]
fn kind_of_a_nexus_failure() {
    assert_eq!(results("NexusKind", failures("greet")), ["application", "canceled", "done", "handler", "server", "terminated", "timeout"]);
}

#[test]
fn rethrown_cause_ends_the_workflow() {
    let expected =
        [r#"CanceledFailure {"constant":"Opaque"}"#, r#"ChildWorkflowFailure {"constant":"Opaque"}"#, r#"TimeoutFailure "Child workflow timeout""#, "done"];

    assert_eq!(results("RethrownCause", failures("ShipmentWorkflow")), expected);
}

fn given(failure: Value) -> Value {
    json!({ "results": { "pay": ["done"] }, "failures": { "pay": [failure] } })
}

#[test]
fn given_timeout() {
    assert_eq!(results("GivenKind", given(json!({ "class": "TimeoutFailure", "type": "StartToClose" }))), ["done", "timeout 1"]);
}

#[test]
fn given_application_failure() {
    let failure = json!({ "class": "ApplicationFailure", "message": "broken", "type": "Declined", "nonRetryable": true });

    assert_eq!(results("GivenKind", given(failure)), ["broken Declined final", "done"]);
}

#[test]
fn given_message() {
    assert_eq!(results("GivenKind", given(json!("broken"))), ["done", "other", "timeout 1", "timeout 3", r#"{"constant":"Opaque"}"#]);
}

#[test]
fn details_of_an_application_failure() {
    assert_eq!(results("ApplicationDetails", failures("pay")), ["details", "done", "no details", "other"]);
}

#[test]
fn details_of_a_child_failure_and_a_cancellation() {
    assert_eq!(results("CauseDetails", failures("ShipmentWorkflow")), ["canceled", "canceled with details", "done", "other"]);
}

#[test]
fn server_failure_has_no_retry() {
    assert_eq!(results("ServerRetry", failures("pay")), ["done", "final", "other"]);
}

#[test]
fn details_of_a_timeout() {
    assert_eq!(results("TimeoutDetails", failures("pay")), ["done", "heartbeat", "no heartbeat", "other"]);
}

fn refusal(name: &str, settings: Value) -> String {
    let project = Project::open(&project()).unwrap();

    Model::convert(&project, &format!("App\\Failures\\{name}Workflow"), &options(settings)).err().unwrap().to_string()
}

#[test]
fn class_that_an_activity_cannot_give() {
    assert_eq!(
        refusal("GivenKind", given(json!({ "class": "TerminatedFailure" }))),
        r#"The operation pay cannot fail with {"class":"TerminatedFailure"}. Its options and the server permit these classes: ApplicationFailure, TimeoutFailure, ServerFailure. A timeout needs the option that sets it and that ends first."#
    );
}

#[test]
fn timeout_that_no_option_sets() {
    assert_eq!(
        refusal("GivenKind", given(json!({ "class": "TimeoutFailure", "type": "Heartbeat" }))),
        r#"The operation pay cannot fail with {"class":"TimeoutFailure","type":"Heartbeat"}. Its options and the server permit these classes: ApplicationFailure, TimeoutFailure, ServerFailure. A timeout needs the option that sets it and that ends first."#
    );
}

#[test]
fn retry_attribute_ends_the_retries() {
    assert_eq!(results("RetryAttribute", failures("pay")), ["done", "other", "timeout"]);
}

#[test]
fn retry_attribute_ends_the_lost_attempts() {
    let mut settings = failures("pay");
    settings["lostAttempts"] = json!(2);
    let options = options(settings);
    let graph = specification("App\\Failures\\RetryAttributeWorkflow", &options).graph();

    assert_eq!(graph.paths().len(), 4);
}

#[test]
fn final_exception_ends_the_failures() {
    assert_eq!(results("FinalException", failures("pay")), ["done", "final", "other", "retryable", "timeout"]);
}

#[test]
fn whole_window_also_limits_the_queue() {
    assert_eq!(results("QueueTimeout", failures("pay")), ["done", "other", "timeout 2", "timeout 3"]);
}

#[test]
fn created_failure_with_all_arguments() {
    assert_eq!(results("CreatedFailure", json!({})), [r#"ApplicationFailure "Declined: no\n\nnonRetryable=true""#]);
}

#[test]
fn details_of_a_caught_created_failure() {
    assert_eq!(results("CaughtCreatedFailure", json!({})), ["exact"]);
}

#[test]
fn message_that_a_subclass_makes() {
    assert_eq!(results("ThrownSubclass", json!({})), [r#"ApplicationFailure {"constant":"Opaque"}"#]);
}

#[test]
fn message_that_an_exception_class_makes() {
    assert_eq!(results("ThrownException", json!({})), [r#"ReservationException {"constant":"Opaque"}"#]);
}

#[test]
fn signal_failure_ends_the_run() {
    let settings = json!({ "signals": { "fail": [["application"], ["plain"]], "finish": [[]] } });

    let expected = [r#"CompleteWorkflow: ApplicationFailure "Declined: no\n\nnonRetryable=true""#, r#"CompleteWorkflow: DomainException "plain""#];

    assert_eq!(failed_commands("SignalFailure", settings), expected);
}

#[test]
fn signal_cancellation_ends_the_run() {
    assert_eq!(
        failed_commands("SignalCancellation", json!({ "signals": { "fail": [[]], "finish": [[]] } })),
        [r#"CompleteWorkflow: CanceledFailure "by hand""#]
    );
}

fn updates(name: &str) -> Vec<String> {
    failed_commands(name, json!({ "signals": { "finish": [[]] }, "updates": { "change": [["application"], ["plain"]] }, "maxMessages": 2 }))
}

#[test]
fn update_failure_rejects_the_update() {
    let expected = [r#"UpdateCompleted: ApplicationFailure "Declined: no\n\nnonRetryable=true""#, r#"UpdateCompleted: DomainException "plain""#];

    assert_eq!(updates("UpdateFailure"), expected);
}

#[test]
fn late_update_failure_ends_only_the_update() {
    assert_eq!(updates("LateUpdateFailure"), [r#"UpdateCompleted: ApplicationFailure "Declined: no\n\nnonRetryable=true""#]);
}

#[test]
fn validator_failure_rejects_the_update() {
    assert_eq!(updates("ValidatorFailure"), [r#"UpdateValidated: ApplicationFailure "Declined: no\n\nnonRetryable=true""#]);
}

#[test]
fn query_failure_does_not_change_the_run() {
    let nothing: [&str; 0] = [];

    assert_eq!(failed_commands("QueryFailure", json!({ "signals": { "finish": [[]] } })), nothing);
}

#[test]
fn message_of_a_subclass_without_a_constructor() {
    assert_eq!(results("ThrownPlainSubclass", json!({})), [r#"ApplicationFailure "Limit: no\n\nnonRetryable=true""#]);
}

fn verdict_with(name: &str, mut settings: Value) -> (Verdict, Option<String>) {
    settings["standard"] = json!(false);
    settings["rules"] = json!({ "Never": { "never": { "equals": [{ "result": [] }, { "value": "bad" }] } } });
    let outcome = checked(&format!("App\\Failures\\{name}Workflow"), &settings, "model").unwrap().remove(0);

    (outcome.verdict, outcome.message)
}

fn verdict(name: &str) -> (Verdict, Option<String>) {
    verdict_with(name, failures("pay"))
}

fn states(name: &str, failure: Value) -> Value {
    specification(&format!("App\\Failures\\{name}Workflow"), &options(given(failure))).check()["distinct"].clone()
}

#[test]
fn unknown_message_does_not_tell_the_kinds_apart() {
    assert_eq!(states("MessageOfCause", json!({})), states("MessageOfCause", json!({ "class": "ApplicationFailure" })));
}

#[test]
fn message_of_the_wrapper_does_not_tell_the_kinds_apart() {
    assert_eq!(states("MessageOfWrapper", json!({})), states("MessageOfWrapper", json!({ "class": "ApplicationFailure" })));
}

#[test]
fn message_of_the_cause_is_unknown() {
    assert_eq!(results("MessageOfCause", failures("pay")), [r#"ActivityFailure """#, "done", r#"{"constant":"Opaque"}"#]);
}

#[test]
fn message_of_the_wrapper_is_empty() {
    assert_eq!(results("MessageOfWrapper", failures("pay")), ["", r#"ActivityFailure """#, "done"]);
}

const HOLDS: (Verdict, Option<String>) = (Verdict::Holds, None);

fn possible(condition: &str, place: &str, reason: &str) -> (Verdict, Option<String>) {
    let message = format!(
        r#"The rule Never is violated. The run takes a branch on data that the model does not know: {condition} in workflows/Failures/{place}. {reason}. Give the option "failures" with the class of the failure, for example {{"failures": {{"pay": [{{"class": "TimeoutFailure"}}]}}}}."#
    );

    (Verdict::Possible, Some(message))
}

#[test]
fn heartbeat_over_the_attempt_never_fires() {
    assert_eq!(verdict("HeartbeatOverStart"), HOLDS);
}

#[test]
fn heartbeat_over_the_attempt_is_never_caught() {
    assert_eq!(verdict("HeartbeatOverStartCaught"), HOLDS);
}

#[test]
fn attempt_over_the_window_never_ends_first() {
    assert_eq!(verdict("StartOverWindow"), HOLDS);
}

#[test]
fn attempt_over_the_window_is_never_caught() {
    assert_eq!(verdict("StartOverWindowCaught"), HOLDS);
}

#[test]
fn window_over_the_whole_attempt_never_ends_first() {
    assert_eq!(verdict("AttemptInsideWindow"), HOLDS);
}

#[test]
fn window_over_the_whole_attempt_is_never_caught() {
    assert_eq!(verdict("AttemptInsideWindowCaught"), HOLDS);
}

#[test]
fn timeout_of_one_attempt_is_certain() {
    assert_eq!(verdict("OneAttempt").0, Verdict::Violated);
}

#[test]
fn caught_timeout_of_one_attempt_is_certain() {
    assert_eq!(verdict("OneAttemptCaught").0, Verdict::Violated);
}

const RUN_TIMEOUT: &str = "A TimeoutFailure of type 3 needs a run timeout of the client";

#[test]
fn each_call_keeps_its_own_failures() {
    assert_eq!(verdict("TwoCalls"), possible("$failure instanceof TimeoutFailure is true", "TwoCallsWorkflow.php:32", RUN_TIMEOUT));
}

#[test]
fn each_call_keeps_its_own_caught_failures() {
    assert_eq!(verdict("TwoCallsCaught"), possible(r#"the class of $error->getPrevious() is "TimeoutFailure""#, "TwoCallsCaughtWorkflow.php:32", RUN_TIMEOUT));
}

fn unknown_attempts() -> Value {
    let mut settings = failures("pay");
    settings["arguments"] = json!([0]);

    settings
}

const ATTEMPTS: &str = "A TimeoutFailure of type 1 needs a value of withMaximumAttempts() that permits it";

#[test]
fn limit_that_is_not_constant_permits_a_timeout() {
    let expected = possible("$failure instanceof TimeoutFailure is true", "UnknownAttemptsWorkflow.php:27", ATTEMPTS);

    assert_eq!(verdict_with("UnknownAttempts", unknown_attempts()), expected);
}

#[test]
fn limit_that_is_not_constant_permits_a_caught_timeout() {
    let expected = possible(r#"the class of $error->getPrevious() is "TimeoutFailure""#, "UnknownAttemptsCaughtWorkflow.php:27", ATTEMPTS);

    assert_eq!(verdict_with("UnknownAttemptsCaught", unknown_attempts()), expected);
}

const CHILD: &str = "An ActivityFailure needs a child workflow that ends with it";

#[test]
fn code_of_the_child_decides_its_failure() {
    let expected = possible("$failure instanceof ActivityFailure is true", "QuietChildWorkflow.php:25", CHILD);

    assert_eq!(verdict_with("QuietChild", failures("ShipmentWorkflow")), expected);
}

#[test]
fn code_of_the_child_decides_its_caught_failure() {
    let expected = possible(r#"the class of $error->getPrevious() is "ActivityFailure""#, "QuietChildCaughtWorkflow.php:25", CHILD);

    assert_eq!(verdict_with("QuietChildCaught", failures("ShipmentWorkflow")), expected);
}

const RETRYABLE: &str = "The code of the activity decides isNonRetryable()";

#[test]
fn window_ends_the_retries() {
    assert_eq!(verdict("RetryOutsideWindow"), possible("$failure->isNonRetryable() is false", "RetryOutsideWindowWorkflow.php:27", RETRYABLE));
}

#[test]
fn window_ends_the_retries_of_a_caught_failure() {
    assert_eq!(verdict("RetryOutsideWindowCaught"), possible("$failure->isNonRetryable() is false", "RetryOutsideWindowCaughtWorkflow.php:30", RETRYABLE));
}

#[test]
fn given_retryable_failure_is_certain() {
    assert_eq!(verdict_with("RetryOutsideWindow", given(json!({ "class": "ApplicationFailure", "nonRetryable": false }))).0, Verdict::Violated);
}

#[test]
fn code_of_the_activity_decides_the_cause_of_a_caught_failure() {
    let expected =
        possible("$failure->getPrevious() === null is false", "CauseOfCaughtWorkflow.php:28", "The code of the activity decides the cause of this failure");

    assert_eq!(verdict("CauseOfCaught"), expected);
}

#[test]
fn document_has_the_table_of_the_kinds() {
    let document = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/model.md")).unwrap();
    let (_, table) = document.split_once("| Operation | Class of the cause |").unwrap();
    let (table, _) = table.split_once("\n\n").unwrap();

    assert_eq!(format!("| Operation | Class of the cause |{table}\n"), twa::kinds_of_failures());
}

#[test]
fn kind_of_a_local_activity_failure() {
    assert_eq!(results("LocalKind", failures("pay")), [r#"TimeoutFailure "deadline exceeded""#, "bad", "done", "other"]);
}

#[test]
fn code_of_a_local_activity_decides_its_caught_failure() {
    let reason = "A CanceledFailure needs a local activity that throws it";
    let expected = possible(r#"the class of the failure of pay is "CanceledFailure""#, "LocalKindWorkflow.php:22", reason);

    assert_eq!(verdict("LocalKind"), expected);
}

#[test]
fn named_failure_of_a_local_activity_on_both_engines() {
    let mut settings = given(json!({ "class": "ApplicationFailure", "message": "down" }));
    settings["rules"] = json!({ "Other": { "never": { "equals": [{ "result": [] }, { "value": "other" }] } } });

    compare("App\\Failures\\LocalKindWorkflow", settings, &[]);
}

#[test]
fn lost_last_attempt_has_each_timeout_that_the_options_set() {
    let settings = json!({ "results": { "pay": ["done"] }, "lostAttempts": 3 });

    assert_eq!(results("TimeoutType", settings), ["done", "heartbeat", "schedule to close", "start to close"]);
}
