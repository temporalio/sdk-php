use crate::support::{bounded, project};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const MONEY: &str = "App\\MoneyTransferWorkflow";
const TRIP: &str = "App\\TripBookingWorkflow";
const SIGNAL: &str = "App\\SignalWorkflow";
const TIMER: &str = "App\\TimerWorkflow";
const UPDATE: &str = "App\\UpdateWorkflow";
const SUBSCRIPTION: &str = "App\\SubscriptionWorkflow";
const PARENT: &str = "App\\ParentWorkflow";
const SCOPE: &str = "App\\CancellationScopeWorkflow";

pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/histories").join(format!("{name}.json"));

    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn conform(class: &str, world: Value, history: &Value) -> Result<Value, String> {
    let directory = twa::temp_directory("history").unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("options.json"), world.to_string()).unwrap();
    std::fs::write(directory.join("history.json"), history.to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.arg("conform").arg(project()).arg(class).arg(directory.join("model")).arg(directory.join("options.json")).arg(directory.join("history.json"));
    let output = bounded(&mut command, Duration::from_secs(300));
    std::fs::remove_dir_all(&directory).unwrap();
    let output = output.expect("twa ends in 300 seconds");

    match output.status.code() {
        Some(code @ (0 | 1 | 3)) => {
            let report: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(code, report["conforms"].as_bool().map_or(3, |conforms| i32::from(!conforms)));
            Ok(report)
        }
        Some(2) => Err(String::from_utf8(output.stderr).unwrap().trim_end().to_string()),
        other => panic!("twa exits with {other:?}"),
    }
}

fn event<'a>(history: &'a mut Value, id: &str) -> &'a mut Value {
    history["events"].as_array_mut().unwrap().iter_mut().find(|event| event["eventId"] == id).unwrap()
}

fn replace(history: &mut Value, id: &str, kind: &str, name: &str, attributes: Value) {
    let event = event(history, id).as_object_mut().unwrap();
    event.retain(|name, _| !name.ends_with("EventAttributes"));
    event.insert("eventType".into(), json!(kind));
    event.insert(name.into(), attributes);
}

fn without(mut history: Value, ids: &[&str]) -> Value {
    history["events"].as_array_mut().unwrap().retain(|event| !ids.contains(&event["eventId"].as_str().unwrap()));

    history
}

fn insert(history: &mut Value, after: &str, event: Value) {
    let events = history["events"].as_array_mut().unwrap();
    let position = events.iter().position(|other| other["eventId"] == after).unwrap();
    events.insert(position + 1, event);
}

fn money() -> Value {
    json!({ "arguments": ["A", "B", "ref", 10] })
}

fn trip() -> Value {
    json!({ "arguments": ["Anna"], "results": { "reserveCar": ["car-1"], "bookHotel": ["hotel-1"] }, "batchSize": 2 })
}

fn signals() -> Value {
    json!({ "signals": { "addName": [["Ann"], ["Bob"]], "exit": [[]] }, "maxMessages": 3, "batchSize": 4 })
}

fn update() -> Value {
    json!({ "updates": { "add": [[2]] }, "results": { "price": [3, 4] }, "batchSize": 2 })
}

fn scope() -> Value {
    json!({ "arguments": ["World"], "results": { "composeGreeting": ["Hello, World!", "Bye, World!", "Hola, World!"] }, "batchSize": 3 })
}

fn parent() -> Value {
    json!({ "arguments": ["Ann"], "results": { "Child": ["Ann: go"] }, "failures": { "Child": ["Child: down\n\nnonRetryable=true"] } })
}

fn retried() -> Value {
    let mut history = fixture("money-transfer");
    event(&mut history, "12")["activityTaskStartedEventAttributes"]["attempt"] = json!(3);

    history
}

#[test]
fn money_transfer_conforms() {
    assert_eq!(conform(MONEY, money(), &fixture("money-transfer")), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn activity_id_that_is_not_constant() {
    let refusal = "The activity ID is not constant in UnknownActivityIdWorkflow.php:18. The tool cannot check this construct yet.";

    assert_eq!(conform("App\\Unsupported\\UnknownActivityIdWorkflow", json!({}), &fixture("parent")), Err(refusal.into()));
}

#[test]
fn text_does_not_match_a_null_result() {
    let mut history = fixture("money-transfer");
    event(&mut history, "7")["activityTaskCompletedEventAttributes"]["result"]["payloads"][0] =
        json!({ "metadata": { "encoding": "anNvbi9wbGFpbg==" }, "data": "IlBocE51bGwi" });
    let verdict = json!({
        "conforms": false,
        "task": 2,
        "events": [7],
        "message": "The model does not allow the workflow task 2 with: the result \"PhpNull\" of withdraw."
    });

    assert_eq!(conform(MONEY, money(), &history), Ok(verdict));
}

#[test]
fn null_does_not_match_a_text_result() {
    let mut world = money();
    world["results"] = json!({ "withdraw": ["PhpNull"] });
    let verdict = json!({
        "conforms": false,
        "task": 2,
        "events": [7],
        "message": "The operation withdraw returns null, and the world does not list this result."
    });

    assert_eq!(conform(MONEY, world, &fixture("money-transfer")), Ok(verdict));
}

fn failed_transfer() -> Value {
    json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["Bank: closed\n\nnonRetryable=true"] } })
}

#[test]
fn money_transfer_with_a_failure_conforms() {
    assert_eq!(conform(MONEY, failed_transfer(), &fixture("money-transfer-failed")), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn wrong_activity_type() {
    let mut history = fixture("money-transfer-failed");
    event(&mut history, "5")["activityTaskScheduledEventAttributes"]["activityType"]["name"] = json!("wrong");
    let verdict = json!({
        "conforms": false, "task": 1, "events": [5],
        "message": "The workflow task 1 of the history sends other commands than the code.",
        "history": ["ExecuteActivity wrong"], "code": [{ "command": "ExecuteActivity withdraw", "at": ["workflows/MoneyTransferWorkflow.php:29"] }]
    });

    assert_eq!(conform(MONEY, failed_transfer(), &history), Ok(verdict));
}

#[test]
fn activity_input_can_change() {
    let mut history = fixture("money-transfer-failed");
    event(&mut history, "5")["activityTaskScheduledEventAttributes"]["input"]["payloads"][0]["data"] = json!("IkIi");

    assert_eq!(conform(MONEY, failed_transfer(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn activity_prefix_can_change() {
    let mut history = fixture("money-transfer-failed");
    event(&mut history, "5")["activityTaskScheduledEventAttributes"]["activityType"]["name"] = json!("bank.account.withdraw");

    assert_eq!(conform(MONEY, failed_transfer(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn signal_name_keeps_its_prefix() {
    let mut history = fixture("parent");
    event(&mut history, "10")["signalExternalWorkflowExecutionInitiatedEventAttributes"]["signalName"] = json!("child.unblock");
    let verdict = json!({
        "conforms": false, "task": 2, "events": [10],
        "message": "The workflow task 2 of the history sends other commands than the code.",
        "history": ["SignalExternalWorkflow child.unblock"], "code": [{ "command": "SignalExternalWorkflow unblock", "at": ["workflows/ParentWorkflow.php:19"] }]
    });

    assert_eq!(conform(PARENT, parent(), &history), Ok(verdict));
}

#[test]
fn activity_order_in_one_task() {
    let mut history = fixture("trip-booking");
    event(&mut history, "23")["activityTaskScheduledEventAttributes"]["activityType"]["name"] = json!("cancelHotel");
    event(&mut history, "24")["activityTaskScheduledEventAttributes"]["activityType"]["name"] = json!("cancelCar");
    let mut world = trip();
    world["failures"] = json!({ "bookFlight": ["Full: No seats\n\nnonRetryable=true"] });
    let verdict = json!({
        "conforms": false, "task": 4, "events": [23, 24],
        "message": "The workflow task 4 of the history sends other commands than the code.",
        "history": ["ExecuteActivity cancelHotel", "ExecuteActivity cancelCar"],
        "code": [{ "command": "ExecuteActivity cancelCar", "at": ["workflows/TripBookingWorkflow.php:34"] }, { "command": "ExecuteActivity cancelHotel", "at": ["workflows/TripBookingWorkflow.php:37"] }]
    });

    assert_eq!(conform(TRIP, world, &history), Ok(verdict));
}

#[test]
fn missing_timer_cancellation() {
    let mut history = fixture("subscription-cancelled");
    replace(
        &mut history,
        "16",
        "EVENT_TYPE_REQUEST_CANCEL_EXTERNAL_WORKFLOW_EXECUTION_INITIATED",
        "requestCancelExternalWorkflowExecutionInitiatedEventAttributes",
        json!({}),
    );
    let world = json!({ "arguments": ["user"], "cancellable": true, "maxOperations": 9 });
    let verdict = json!({
        "conforms": false, "task": 3, "events": [16, 17],
        "message": "The workflow task 3 of the history sends other commands than the code.",
        "history": ["RequestCancelExternalWorkflow", "ExecuteActivity processSubscriptionCancellation"],
        "code": [{ "command": "CancelTimer" }, { "command": "ExecuteActivity processSubscriptionCancellation", "at": ["workflows/SubscriptionWorkflow.php:48"] }]
    });

    assert_eq!(conform(SUBSCRIPTION, world, &history), Ok(verdict));
}

#[test]
fn version_marker_and_upsert_are_ignored() {
    let mut history = fixture("money-transfer");
    insert(&mut history, "4", version_marker("MQ=="));
    insert(&mut history, "100", version_upsert());

    assert_eq!(conform(MONEY, money(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn trip_booking_with_a_failure_conforms() {
    let mut world = trip();
    world["failures"] = json!({ "bookFlight": ["Full: No seats\n\nnonRetryable=true"] });

    assert_eq!(conform(TRIP, world, &fixture("trip-booking")), Ok(json!({ "conforms": true, "tasks": 5 })));
}

#[test]
fn signals_conform() {
    assert_eq!(conform(SIGNAL, signals(), &fixture("signal")), Ok(json!({ "conforms": true, "tasks": 1 })));
}

#[test]
fn signals_of_registered_handlers_conform() {
    assert_eq!(conform("App\\Messages\\RegisteredSignalWorkflow", signals(), &fixture("signal")), Ok(json!({ "conforms": true, "tasks": 1 })));
}

#[test]
fn timer_conforms() {
    assert_eq!(conform(TIMER, json!({}), &fixture("timer")), Ok(json!({ "conforms": true, "tasks": 2 })));
}

#[test]
fn two_completions_in_one_task_conform() {
    assert_eq!(conform(UPDATE, update(), &fixture("update")), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn cancellation_conforms() {
    let world = json!({ "arguments": ["user"], "cancellable": true, "maxOperations": 9 });

    assert_eq!(conform(SUBSCRIPTION, world, &fixture("subscription-cancelled")), Ok(json!({ "conforms": true, "tasks": 5 })));
}

#[test]
fn child_workflow_conforms() {
    assert_eq!(conform(PARENT, parent(), &fixture("parent")), Ok(json!({ "conforms": true, "tasks": 4 })));
}

#[test]
fn child_workflow_failure_conforms() {
    let mut history = fixture("parent");
    let failure =
        json!({ "message": "Child: down\n\nnonRetryable=true", "source": "PHP_SDK", "applicationFailureInfo": { "type": "Child", "nonRetryable": true } });
    let attributes = json!({ "failure": failure, "initiatedEventId": "5", "startedEventId": "6", "retryState": "RETRY_STATE_NON_RETRYABLE_FAILURE" });
    replace(&mut history, "15", "EVENT_TYPE_CHILD_WORKFLOW_EXECUTION_FAILED", "childWorkflowExecutionFailedEventAttributes", attributes);
    let closed = json!({ "failure": failure, "workflowTaskCompletedEventId": "18" });
    replace(&mut history, "19", "EVENT_TYPE_WORKFLOW_EXECUTION_FAILED", "workflowExecutionFailedEventAttributes", closed);

    assert_eq!(conform(PARENT, parent(), &history), Ok(json!({ "conforms": true, "tasks": 4 })));
}

#[test]
fn completion_after_a_cancellation_request_conforms() {
    assert_eq!(conform(SCOPE, scope(), &fixture("cancellation-scope")), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn cancelled_activity_conforms() {
    let mut history = fixture("cancellation-scope");
    let canceled = json!({ "scheduledEventId": "5", "startedEventId": "16", "latestCancelRequestedEventId": "15" });
    replace(&mut history, "17", "EVENT_TYPE_ACTIVITY_TASK_CANCELED", "activityTaskCanceledEventAttributes", canceled);

    assert_eq!(conform(SCOPE, scope(), &history), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn signal_after_a_completion_in_one_task_conforms() {
    let mut history = fixture("timer");
    let input = json!({ "payloads": [{ "metadata": { "encoding": "anNvbi9wbGFpbg==" }, "data": "IkFubiI=" }] });
    let signal = json!({ "eventId": "100", "eventType": "EVENT_TYPE_WORKFLOW_EXECUTION_SIGNALED", "workflowExecutionSignaledEventAttributes": { "signalName": "addName", "input": input } });
    insert(&mut history, "6", signal);

    assert_eq!(conform(TIMER, json!({ "signals": { "addName": [["Ann"]] }, "batchSize": 2 }), &history), Ok(json!({ "conforms": true, "tasks": 2 })));
}

#[test]
fn named_arguments_conform() {
    let world = json!({ "arguments": { "small": ["A", "B", "ref", 1], "usual": ["A", "B", "ref", 10] } });

    assert_eq!(conform(MONEY, world, &fixture("money-transfer")), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn lost_attempts_conform() {
    let world = json!({ "arguments": ["A", "B", "ref", 10], "lostAttempts": 2 });

    assert_eq!(conform(MONEY, world, &retried()), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn invariants_of_the_world_do_not_change_the_verdict() {
    let world = json!({ "arguments": ["A", "B", "ref", 10], "invariants": { "NeverCompletes": "Status /= \"completed\"" } });

    assert_eq!(conform(MONEY, world, &fixture("money-transfer")), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn failure_that_the_world_does_not_list() {
    let verdict = json!({
        "conforms": false,
        "task": 4,
        "events": [19],
        "message": "The operation bookFlight fails with \"Full: No seats\\n\\nnonRetryable=true\", and the world does not list this failure."
    });

    assert_eq!(conform(TRIP, trip(), &fixture("trip-booking")), Ok(verdict));
}

fn flight_timeout() -> Value {
    let mut history = fixture("trip-booking");
    let failure =
        json!({ "message": "activity StartToClose timeout", "source": "Server", "timeoutFailureInfo": { "timeoutType": "TIMEOUT_TYPE_START_TO_CLOSE" } });
    let attributes = json!({ "failure": failure, "scheduledEventId": "17", "startedEventId": "18", "retryState": "RETRY_STATE_TIMEOUT" });
    replace(&mut history, "19", "EVENT_TYPE_ACTIVITY_TASK_TIMED_OUT", "activityTaskTimedOutEventAttributes", attributes);

    history
}

#[test]
fn timeout_that_the_world_does_not_list() {
    let verdict = json!({ "conforms": false, "task": 4, "events": [19], "message": "The operation bookFlight fails with TimeoutFailure, and the world does not list this failure." });

    assert_eq!(conform(TRIP, trip(), &flight_timeout()), Ok(verdict));
}

fn flight_failure_over_the_size_limit() -> Value {
    let mut history = fixture("trip-booking");
    event(&mut history, "19")["activityTaskFailedEventAttributes"]["failure"] =
        json!({ "message": "Failure exceeds size limit.", "source": "Server", "serverFailureInfo": { "nonRetryable": true } });

    history
}

#[test]
fn server_failure_that_the_world_lists_conforms() {
    let mut world = trip();
    world["failures"] = json!({ "bookFlight": [{ "class": "ServerFailure" }] });

    assert_eq!(conform(TRIP, world, &flight_failure_over_the_size_limit()), Ok(json!({ "conforms": true, "tasks": 5 })));
}

#[test]
fn server_failure_with_a_failure_of_an_unknown_kind_conforms() {
    let mut world = trip();
    world["failures"] = json!({ "bookFlight": ["down"] });

    assert_eq!(conform(TRIP, world, &flight_failure_over_the_size_limit()), Ok(json!({ "conforms": true, "tasks": 5 })));
}

#[test]
fn timeout_that_the_options_do_not_permit() {
    let mut world = trip();
    world["failures"] = json!({ "bookFlight": ["down"] });
    let verdict = json!({
        "conforms": false, "task": 4, "events": [19],
        "message": "The model does not allow the workflow task 4 with: the failure \"activity StartToClose timeout\" of bookFlight."
    });

    assert_eq!(conform(TRIP, world, &flight_timeout()), Ok(verdict));
}

#[test]
fn unsupported_failure_kind() {
    let mut history = fixture("money-transfer-failed");
    let failure = &mut event(&mut history, "13")["activityTaskFailedEventAttributes"]["failure"];
    failure.as_object_mut().unwrap().remove("applicationFailureInfo");
    failure["resetWorkflowFailureInfo"] = json!({});
    let mut world = money();
    world["failures"] = json!({ "deposit": ["Bank: closed\n\nnonRetryable=true"] });

    assert_eq!(conform(MONEY, world, &history), Err("The history event 13 has the failure resetWorkflowFailureInfo, which is not supported.".into()));
}

#[test]
fn failure_with_a_cause_that_the_code_does_not_read() {
    let mut history = fixture("trip-booking");
    let cause = json!({ "message": "Socket closed", "source": "PHP_SDK", "applicationFailureInfo": { "type": "RuntimeException" } });
    event(&mut history, "19")["activityTaskFailedEventAttributes"]["failure"]["cause"] = cause;
    let mut world = trip();
    world["failures"] = json!({ "bookFlight": ["Full: No seats\n\nnonRetryable=true"] });

    assert_eq!(conform(TRIP, world, &history), Ok(json!({ "conforms": true, "tasks": 5 })));
}

#[test]
fn signal_that_the_world_does_not_list() {
    let mut world = signals();
    world["signals"]["addName"] = json!([["Ann"]]);
    let verdict =
        json!({ "conforms": false, "task": 1, "events": [1, 3, 4, 5], "message": "The signal addName with the arguments [\"Bob\"] is not in the world." });

    assert_eq!(conform(SIGNAL, world, &fixture("signal")), Ok(verdict));
}

#[test]
fn update_that_the_world_does_not_list() {
    let mut world = update();
    world["updates"]["add"] = json!([[3]]);
    let verdict = json!({ "conforms": false, "task": 2, "events": [8], "message": "The update add with the arguments [2] is not in the world." });

    assert_eq!(conform(UPDATE, world, &fixture("update")), Ok(verdict));
}

#[test]
fn result_that_the_world_does_not_list() {
    let mut world = update();
    world["results"]["price"] = json!([3, 5]);
    let verdict =
        json!({ "conforms": false, "task": 3, "events": [12, 15], "message": "The operation price returns 4, and the world does not list this result." });

    assert_eq!(conform(UPDATE, world, &fixture("update")), Ok(verdict));
}

#[test]
fn two_completions_in_one_task_need_a_larger_batch() {
    let mut world = update();
    world["batchSize"] = json!(1);
    let verdict = json!({ "conforms": false, "task": 3, "events": [12, 15], "message": "The workflow task has 2 events, and batchSize is 1." });

    assert_eq!(conform(UPDATE, world, &fixture("update")), Ok(verdict));
}

#[test]
fn more_messages_than_the_world_allows() {
    let mut world = signals();
    world["maxMessages"] = json!(2);
    let verdict = json!({ "conforms": false, "task": 1, "events": [1, 3, 4, 5], "message": "The number of signals and updates is 3, and maxMessages is 2." });

    assert_eq!(conform(SIGNAL, world, &fixture("signal")), Ok(verdict));
}

#[test]
fn cancellation_that_the_world_does_not_allow() {
    let verdict = json!({ "conforms": false, "task": 3, "events": [12], "message": "The run gets a cancellation request, and the world is not cancellable." });

    assert_eq!(conform(SUBSCRIPTION, json!({ "arguments": ["user"], "maxOperations": 9 }), &fixture("subscription-cancelled")), Ok(verdict));
}

#[test]
fn more_lost_attempts_than_the_world_allows() {
    let world = json!({ "arguments": ["A", "B", "ref", 10], "lostAttempts": 1 });
    let verdict = json!({ "conforms": false, "task": 3, "events": [12], "message": "The number of lost attempts is 2, and lostAttempts is 1." });

    assert_eq!(conform(MONEY, world, &retried()), Ok(verdict));
}

#[test]
fn arguments_that_the_world_does_not_list() {
    let verdict = json!({ "conforms": false, "task": 1, "events": [1], "message": "The run starts with the arguments [\"A\",\"B\",\"ref\",10], and the world does not list them." });

    assert_eq!(conform(MONEY, json!({ "arguments": ["A", "B", "ref", 1] }), &fixture("money-transfer")), Ok(verdict));
}

#[test]
fn completion_of_an_operation_that_was_never_scheduled() {
    let verdict = json!({
        "conforms": false,
        "task": 3,
        "events": [13],
        "message": "The history event 13 ActivityTaskCompleted refers to an operation that the workflow did not start."
    });

    assert_eq!(conform(MONEY, money(), &without(fixture("money-transfer"), &["11", "12"])), Ok(verdict));
}

#[test]
fn child_completion_refers_to_an_activity() {
    let mut history = fixture("money-transfer");
    let attributes = json!({ "initiatedEventId": "5" });
    replace(&mut history, "7", "EVENT_TYPE_CHILD_WORKFLOW_EXECUTION_COMPLETED", "childWorkflowExecutionCompletedEventAttributes", attributes);
    let verdict = json!({
        "conforms": false,
        "task": 2,
        "events": [7],
        "message": "The history event 7 ChildWorkflowExecutionCompleted refers to the operation of the event 5 ActivityTaskScheduled."
    });

    assert_eq!(conform(MONEY, money(), &history), Ok(verdict));
}

#[test]
fn timer_order_of_changed_durations() {
    let started = |id: &str| json!({ "eventId": id, "eventType": "EVENT_TYPE_TIMER_STARTED", "timerStartedEventAttributes": { "timerId": id } });
    let fired = |id: &str, timer: &str| json!({ "eventId": id, "eventType": "EVENT_TYPE_TIMER_FIRED", "timerFiredEventAttributes": { "timerId": timer, "startedEventId": timer } });
    let task = |id: u64| {
        [
            json!({ "eventId": id.to_string(), "eventType": "EVENT_TYPE_WORKFLOW_TASK_STARTED", "workflowTaskStartedEventAttributes": {} }),
            json!({ "eventId": (id + 1).to_string(), "eventType": "EVENT_TYPE_WORKFLOW_TASK_COMPLETED", "workflowTaskCompletedEventAttributes": { "startedEventId": id.to_string() } }),
        ]
    };
    let start = json!({ "eventId": "1", "eventType": "EVENT_TYPE_WORKFLOW_EXECUTION_STARTED", "workflowExecutionStartedEventAttributes": { "workflowType": { "name": "Flow" } } });
    let activity = json!({ "eventId": "12", "eventType": "EVENT_TYPE_ACTIVITY_TASK_SCHEDULED", "activityTaskScheduledEventAttributes": { "activityId": "12", "activityType": { "name": "a" } } });
    let first = [vec![start], task(2).to_vec(), vec![started("4"), started("5"), fired("6", "4")]].concat();
    let events = [first, task(7).to_vec(), vec![fired("9", "5")], task(10).to_vec(), vec![activity]].concat();

    assert_eq!(conform("App\\Compatible\\LongTimerFirst", json!({}), &json!({ "events": events })), Ok(json!({ "conforms": true, "tasks": 3 })));
}

#[test]
fn timer_fired_refers_to_an_activity() {
    let mut history = fixture("timer");
    let attributes = json!({ "activityType": { "name": "withdraw" } });
    replace(&mut history, "5", "EVENT_TYPE_ACTIVITY_TASK_SCHEDULED", "activityTaskScheduledEventAttributes", attributes);
    let verdict = json!({
        "conforms": false,
        "task": 2,
        "events": [6],
        "message": "The history event 6 TimerFired refers to the operation of the event 5 ActivityTaskScheduled."
    });

    assert_eq!(conform(TIMER, json!({}), &history), Ok(verdict));
}

#[test]
fn false_cancel_request_precedes_second_completion() {
    let mut history = fixture("money-transfer");
    let cancel = json!({
        "eventId": "100",
        "eventType": "EVENT_TYPE_ACTIVITY_TASK_CANCEL_REQUESTED",
        "activityTaskCancelRequestedEventAttributes": { "scheduledEventId": "5" }
    });
    insert(&mut history, "11", cancel);
    let mut completion = event(&mut history, "7").clone();
    completion["eventId"] = json!("101");
    insert(&mut history, "13", completion);
    let mut world = money();
    world["batchSize"] = json!(2);
    let verdict = json!({
        "conforms": false, "task": 2, "events": [11, 100],
        "history": ["ExecuteActivity deposit", "CancelActivity"], "code": [{ "command": "ExecuteActivity deposit", "at": ["workflows/MoneyTransferWorkflow.php:30"] }],
        "message": "The workflow task 2 of the history sends other commands than the code."
    });

    assert_eq!(conform(MONEY, world, &history), Ok(verdict));
}

#[test]
fn second_completion_of_an_operation() {
    let mut history = fixture("money-transfer");
    let mut completion = event(&mut history, "7").clone();
    completion["eventId"] = json!("100");
    insert(&mut history, "13", completion);
    let world = json!({ "arguments": ["A", "B", "ref", 10], "batchSize": 2 });
    let verdict = json!({
        "conforms": false,
        "task": 3,
        "events": [13, 100],
        "message": "The model does not allow the workflow task 3 with: the result null of deposit, the result null of withdraw."
    });

    assert_eq!(conform(MONEY, world, &history), Ok(verdict));
}

#[test]
fn empty_task_keeps_its_number() {
    let verdict = json!({
        "conforms": false, "task": 2, "events": [11],
        "history": ["ExecuteActivity deposit"], "code": [],
        "message": "The workflow task 2 of the history sends other commands than the code."
    });

    assert_eq!(conform(MONEY, money(), &without(fixture("money-transfer"), &["7"])), Ok(verdict));
}

#[test]
fn failed_history_allows_completion() {
    let mut history = fixture("money-transfer");
    let closed = json!({ "failure": { "message": "lost" }, "workflowTaskCompletedEventId": "16" });
    replace(&mut history, "17", "EVENT_TYPE_WORKFLOW_EXECUTION_FAILED", "workflowExecutionFailedEventAttributes", closed);
    assert_eq!(conform(MONEY, money(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn unsupported_event() {
    let mut history = fixture("money-transfer");
    insert(&mut history, "6", json!({ "eventId": "100", "eventType": "EVENT_TYPE_WORKFLOW_TASK_FAILED" }));
    assert_eq!(conform(MONEY, money(), &history), Err("The history event 100 WorkflowTaskFailed is not supported.".into()));
}

#[test]
fn unsupported_payload_encoding() {
    let mut history = fixture("money-transfer");
    event(&mut history, "7")["activityTaskCompletedEventAttributes"]["result"]["payloads"][0]["metadata"]["encoding"] = json!("YmluYXJ5L3BsYWlu");

    assert_eq!(
        conform(MONEY, money(), &history),
        Err("The history event 7 ActivityTaskCompleted has a payload with the encoding binary/plain, and only json/plain and binary/null are supported.".into())
    );
}

#[test]
fn payload_that_is_not_json() {
    let mut history = fixture("money-transfer");
    let payload = json!({ "metadata": { "encoding": "anNvbi9wbGFpbg==" }, "data": "ew==" });
    event(&mut history, "7")["activityTaskCompletedEventAttributes"]["result"]["payloads"][0] = payload;

    assert_eq!(
        conform(MONEY, money(), &history),
        Err("The history event 7 ActivityTaskCompleted has a payload that is not JSON: EOF while parsing an object at line 1 column 1.".into())
    );
}

mod server {
    use super::{MONEY, PARENT, TIMER, conform, money, parent};
    use crate::support::server::Server;
    use serde_json::json;

    #[test]
    fn money_transfer_history_conforms() {
        let server = Server::start(MONEY);
        server.run("MoneyTransfer", &[json!("A"), json!("B"), json!("ref"), json!(10)]);

        assert_eq!(conform(MONEY, money(), &server.history()), Ok(json!({ "conforms": true, "tasks": 3 })));
    }

    #[test]
    fn timer_history_conforms() {
        let server = Server::start(TIMER);
        server.run("Timer", &[]);

        assert_eq!(conform(TIMER, json!({}), &server.history()), Ok(json!({ "conforms": true, "tasks": 2 })));
    }

    #[test]
    fn child_workflow_history_conforms() {
        let server = Server::start(&format!("{PARENT},App\\ChildWorkflow"));
        server.run("Parent", &[json!("Ann")]);

        let mut settings = parent();
        settings["batchSize"] = json!(2);

        assert_eq!(conform(PARENT, settings, &server.history()).unwrap()["conforms"], true);
    }
}

#[test]
fn start_arguments_from_history() {
    let mut history = first_activity("b");
    event(&mut history, "1")["workflowExecutionStartedEventAttributes"]["input"] =
        json!({"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "IkFubiI="}]});
    assert_eq!(conform("App\\Compatible\\Original", json!({}), &history), Ok(json!({"conforms": true, "tasks": 1})));
}

#[test]
fn replay_without_version_marker() {
    assert_eq!(conform("App\\DefaultVersionWorkflow", money(), &fixture("money-transfer")), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn default_version_starts_an_extra_timer() {
    let verdict = json!({
        "conforms": false, "task": 3, "events": [17], "history": ["CompleteWorkflow"], "code": [{ "command": "NewTimer", "at": ["workflows/DefaultWrongWorkflow.php:33"] }],
        "message": "The workflow task 3 of the history sends other commands than the code."
    });
    assert_eq!(conform("App\\DefaultWrongWorkflow", money(), &fixture("money-transfer")), Ok(verdict));
}

fn first_activity(name: &str) -> Value {
    let mut history = fixture("money-transfer");
    history["events"].as_array_mut().unwrap().truncate(5);
    event(&mut history, "1")["workflowExecutionStartedEventAttributes"]["input"] = json!({});
    event(&mut history, "5")["activityTaskScheduledEventAttributes"]["activityType"]["name"] = json!(name);
    history
}

#[test]
fn replay_with_version_marker() {
    let mut history = first_activity("beta");
    insert(
        &mut history,
        "4",
        json!({
            "eventId": "100", "eventType": "EVENT_TYPE_MARKER_RECORDED",
            "markerRecordedEventAttributes": {"markerName": "Version", "details": {
                "change-id": {"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "InN3YXAi"}]},
                "version": {"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "MQ=="}]}
            }}
        }),
    );
    assert_eq!(conform("App\\Compatible\\Upgraded", json!({}), &history), Ok(json!({"conforms": true, "tasks": 1})));
}

fn side_effect_marker() -> Value {
    json!({
        "eventId": "100", "eventType": "EVENT_TYPE_MARKER_RECORDED",
        "markerRecordedEventAttributes": {"markerName": "SideEffect", "details": {
            "side-effect-id": {"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "MQ=="}]},
            "data": {"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "MQ=="}]}
        }}
    })
}

#[test]
fn replay_side_effect_value() {
    let mut history = first_activity("a");
    insert(&mut history, "4", side_effect_marker());
    assert_eq!(conform("App\\Compatible\\OnlySide", json!({}), &history), Ok(json!({"conforms": true, "tasks": 1})));
}

#[test]
fn replay_side_effect_before_activity() {
    let mut history = fixture("money-transfer");
    insert(&mut history, "4", side_effect_marker());
    assert_eq!(conform("App\\RecordedEffectWorkflow", money(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn cancel_swap() {
    let mut history = without(fixture("cancellation-scope"), &["11", "12", "16", "17", "18", "19", "20", "21"]);
    let mut cancel = event(&mut history, "15").clone();
    cancel["eventId"] = json!("100");
    cancel["activityTaskCancelRequestedEventAttributes"]["scheduledEventId"] = json!("6");
    insert(&mut history, "14", cancel);
    let verdict = json!({
        "conforms": false, "task": 2, "events": [100, 15],
        "message": "The workflow task 2 of the history sends other commands than the code.",
        "history": ["CancelActivity 6", "CancelActivity 5"], "code": [{ "command": "CancelActivity 5" }, { "command": "CancelActivity 6" }]
    });
    assert_eq!(conform(SCOPE, scope(), &history), Ok(verdict));
}

#[test]
fn timer_cancel_target() {
    let mut history = fixture("subscription-cancelled");
    event(&mut history, "16")["timerCanceledEventAttributes"]["timerId"] = json!("another");
    let world = json!({ "arguments": ["user"], "cancellable": true, "maxOperations": 9 });
    let verdict = json!({
        "conforms": false, "task": 3, "events": [16, 17],
        "message": "The workflow task 3 of the history sends other commands than the code.",
        "history": ["CancelTimer another", "ExecuteActivity processSubscriptionCancellation"],
        "code": [{ "command": "CancelTimer 11" }, { "command": "ExecuteActivity processSubscriptionCancellation", "at": ["workflows/SubscriptionWorkflow.php:48"] }]
    });
    assert_eq!(conform(SUBSCRIPTION, world, &history), Ok(verdict));
}

#[test]
fn signal_target() {
    let mut history = fixture("parent");
    event(&mut history, "10")["signalExternalWorkflowExecutionInitiatedEventAttributes"]["workflowExecution"]["workflowId"] = json!("other");
    let verdict = json!({
        "conforms": false, "task": 2, "events": [10],
        "message": "The workflow task 2 of the history sends other commands than the code.",
        "history": ["SignalExternalWorkflow unblock other"], "code": [{ "command": "SignalExternalWorkflow unblock 01a29d19-c3cf-7311-a50f-a53f24e10e13_1", "at": ["workflows/ParentWorkflow.php:19"] }]
    });
    assert_eq!(conform(PARENT, parent(), &history), Ok(verdict));
}

fn extra_command(event: Value, command: &str) {
    let mut history = fixture("money-transfer");
    insert(&mut history, "16", event);
    let verdict = json!({
        "conforms": false, "task": 3, "events": [100, 17],
        "message": "The workflow task 3 of the history sends other commands than the code.",
        "history": [command, "CompleteWorkflow"], "code": [{ "command": "CompleteWorkflow", "at": ["workflows/MoneyTransferWorkflow.php:27"] }]
    });
    assert_eq!(conform(MONEY, money(), &history), Ok(verdict));
}

#[test]
fn extra_side_effect_marker() {
    extra_command(side_effect_marker(), "RecordMarker SideEffect");
}

#[test]
fn extra_local_activity_marker() {
    extra_command(
        json!({
            "eventId": "100", "eventType": "EVENT_TYPE_MARKER_RECORDED",
            "markerRecordedEventAttributes": {"markerName": "LocalActivity"}
        }),
        "RecordMarker LocalActivity",
    );
}

#[test]
fn extra_search_attributes() {
    extra_command(
        json!({
            "eventId": "100", "eventType": "EVENT_TYPE_UPSERT_WORKFLOW_SEARCH_ATTRIBUTES",
            "upsertWorkflowSearchAttributesEventAttributes": {"searchAttributes": {"indexedFields": {"CustomKeywordField": {}}}}
        }),
        "UpsertSearchAttributes",
    );
}

#[test]
fn missing_side_effect_marker() {
    let verdict = json!({
        "conforms": false, "task": 1, "events": [5],
        "message": "The workflow task 1 of the history sends other commands than the code.",
        "history": ["ExecuteActivity withdraw"], "code": [{ "command": "RecordMarker SideEffect", "at": ["workflows/RecordedEffectWorkflow.php:29"] }, { "command": "ExecuteActivity withdraw", "at": ["workflows/RecordedEffectWorkflow.php:30"] }]
    });
    assert_eq!(conform("App\\RecordedEffectWorkflow", money(), &fixture("money-transfer")), Ok(verdict));
}

#[test]
fn update_missing() {
    let history = without(fixture("update"), &["18"]);
    let verdict = json!({
        "conforms": false, "task": 3, "events": [19],
        "message": "The workflow task 3 of the history sends other commands than the code.",
        "history": ["CompleteWorkflow"], "code": [{ "command": "UpdateCompleted update-1" }, { "command": "CompleteWorkflow", "at": ["workflows/UpdateWorkflow.php:28"] }]
    });
    assert_eq!(conform(UPDATE, update(), &history), Ok(verdict));
}

#[test]
fn update_id() {
    let mut history = fixture("update");
    event(&mut history, "18")["workflowExecutionUpdateCompletedEventAttributes"]["meta"]["updateId"] = json!("wrong");
    let verdict = json!({
        "conforms": false, "task": 3, "events": [18, 19],
        "message": "The workflow task 3 of the history sends other commands than the code.",
        "history": ["UpdateCompleted wrong", "CompleteWorkflow"], "code": [{ "command": "UpdateCompleted update-1" }, { "command": "CompleteWorkflow", "at": ["workflows/UpdateWorkflow.php:28"] }]
    });
    assert_eq!(conform(UPDATE, update(), &history), Ok(verdict));
}

#[test]
fn update_swap() {
    let mut history = fixture("update");
    event(&mut history, "8")["workflowExecutionUpdateAcceptedEventAttributes"]["protocolInstanceId"] = json!("order");
    event(&mut history, "18")["workflowExecutionUpdateCompletedEventAttributes"]["meta"]["updateId"] = json!("order");
    history["events"].as_array_mut().unwrap().swap(7, 8);
    let verdict = json!({
        "conforms": false, "task": 2, "events": [9, 8, 10],
        "message": "The workflow task 2 of the history sends other commands than the code.",
        "history": ["ExecuteActivity price", "UpdateAccepted order", "ExecuteActivity price"],
        "code": [{ "command": "UpdateAccepted order" }, { "command": "ExecuteActivity price", "at": ["workflows/UpdateWorkflow.php:36"] }, { "command": "ExecuteActivity price", "at": ["workflows/UpdateWorkflow.php:36"] }]
    });
    assert_eq!(conform(UPDATE, update(), &history), Ok(verdict));
}

#[test]
fn only_paired_version_upsert_is_ignored() {
    let mut history = fixture("money-transfer");
    let mut upsert = version_upsert();
    insert(&mut history, "16", version_marker("MQ=="));
    insert(&mut history, "100", upsert.clone());
    upsert["eventId"] = json!("102");
    insert(&mut history, "101", upsert);
    let verdict = json!({
        "conforms": false, "task": 3, "events": [102, 17],
        "message": "The workflow task 3 of the history sends other commands than the code.",
        "history": ["UpsertSearchAttributes", "CompleteWorkflow"], "code": [{ "command": "CompleteWorkflow", "at": ["workflows/MoneyTransferWorkflow.php:27"] }]
    });
    assert_eq!(conform(MONEY, money(), &history), Ok(verdict));
}

fn version_marker(data: &str) -> Value {
    json!({
        "eventId": "100", "eventType": "EVENT_TYPE_MARKER_RECORDED",
        "markerRecordedEventAttributes": {"markerName": "Version", "details": {
            "change-id": {"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "Ilgi"}]},
            "version": {"payloads": [{"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": data}]}
        }}
    })
}

#[test]
fn version_visible_from_marker_task() {
    let mut history = fixture("money-transfer");
    insert(&mut history, "16", version_marker("MQ=="));
    assert_eq!(conform("App\\EarlyVersionWorkflow", money(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn unsupported_default_while_waiting() {
    let mut history = fixture("update");
    history["events"].as_array_mut().unwrap().truncate(4);
    let verdict = json!({
        "conforms": false, "task": 1, "events": [1],
        "message": "[TMPRL1100] Workflow code removed support of version -1. for \"X\" changeID. The oldest supported version is 1"
    });
    assert_eq!(conform("App\\WaitVersionWorkflow", json!({}), &history), Ok(verdict));
}

#[test]
fn unsupported_marker_while_waiting() {
    let mut history = fixture("update");
    history["events"].as_array_mut().unwrap().truncate(4);
    insert(&mut history, "4", version_marker("Mg=="));
    let verdict = json!({
        "conforms": false, "task": 1, "events": [1],
        "message": "[TMPRL1100] Workflow code is too old to support version 2 for \"X\" changeID. The maximum supported version is 1"
    });
    assert_eq!(conform("App\\WaitVersionWorkflow", json!({}), &history), Ok(verdict));
}

fn accepted_update() -> Value {
    let mut history = fixture("update");
    history["events"].as_array_mut().unwrap().truncate(10);
    event(&mut history, "8")["workflowExecutionUpdateAcceptedEventAttributes"]["acceptedRequest"]["input"]["args"]["payloads"][0]["data"] = json!("LTI=");
    history
}

#[test]
fn accepted_update_skips_validator() {
    let mut world = update();
    world["updates"]["add"] = json!([[-2]]);
    assert_eq!(conform(UPDATE, world, &accepted_update()), Ok(json!({"conforms": true, "tasks": 2})));
}

#[test]
fn accepted_update_without_protocol_flag_skips_validator() {
    let mut history = accepted_update();
    event(&mut history, "4")["workflowTaskCompletedEventAttributes"]["sdkMetadata"]["langUsedFlags"] = json!([]);
    let mut world = update();
    world["updates"]["add"] = json!([[-2]]);
    assert_eq!(conform(UPDATE, world, &history), Ok(json!({"conforms": true, "tasks": 2})));
}

#[test]
fn earlier_command_before_invalid_reply() {
    let verdict = json!({
        "conforms": false, "task": 2, "events": [11],
        "message": "The workflow task 2 of the history sends other commands than the code.",
        "history": ["ExecuteActivity deposit"], "code": [{ "command": "NewTimer", "at": ["workflows/ChangedTransferWorkflow.php:30"] }]
    });
    assert_eq!(conform("App\\ChangedTransferWorkflow", money(), &fixture("money-transfer")), Ok(verdict));
}

#[test]
fn default_before_paired_version_marker() {
    let mut history = fixture("money-transfer");
    insert(&mut history, "16", version_marker("MQ=="));
    insert(
        &mut history,
        "100",
        json!({
            "eventId": "101", "eventType": "EVENT_TYPE_UPSERT_WORKFLOW_SEARCH_ATTRIBUTES",
            "upsertWorkflowSearchAttributesEventAttributes": {"searchAttributes": {"indexedFields": {"TemporalChangeVersion": {}}}}
        }),
    );
    let verdict = json!({
        "conforms": false, "task": 1, "events": [5],
        "message": "The workflow task 1 of the history sends other commands than the code.",
        "history": ["ExecuteActivity withdraw"], "code": [{ "command": "NewTimer", "at": ["workflows/EarlyDefaultWorkflow.php:31"] }]
    });
    assert_eq!(conform("App\\EarlyDefaultWorkflow", money(), &history), Ok(verdict));
}

#[test]
fn unknown_side_effect_id() {
    let mut history = fixture("money-transfer");
    let mut marker = side_effect_marker();
    marker["markerRecordedEventAttributes"]["details"]["side-effect-id"]["payloads"][0]["data"] = json!("OTk=");
    insert(&mut history, "4", marker);
    let verdict =
        json!({"conforms": false, "task": 1, "events": [100], "message": "The history event 100 must give the ID 1 and the result of the side effect."});
    assert_eq!(conform("App\\RecordedEffectWorkflow", money(), &history), Ok(verdict));
}

#[test]
fn missing_side_effect_data() {
    let mut history = fixture("money-transfer");
    let mut marker = side_effect_marker();
    marker["markerRecordedEventAttributes"]["details"].as_object_mut().unwrap().remove("data");
    insert(&mut history, "4", marker);
    let verdict =
        json!({"conforms": false, "task": 1, "events": [100], "message": "The history event 100 must give the ID 1 and the result of the side effect."});
    assert_eq!(conform("App\\RecordedEffectWorkflow", money(), &history), Ok(verdict));
}

#[test]
fn reply_after_unsent_timer() {
    assert_eq!(conform("App\\UnsentTimerWorkflow", money(), &fixture("money-transfer")), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn reply_after_unsent_activity() {
    assert_eq!(conform("App\\UnsentActivityWorkflow", money(), &fixture("money-transfer")), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn child_signal_namespace() {
    let verdict = json!({
        "conforms": false, "task": 2, "events": [10],
        "message": "The workflow task 2 of the history sends other commands than the code.",
        "history": ["SignalExternalWorkflow unblock namespace default"], "code": [{ "command": "SignalExternalWorkflow unblock namespace west", "at": ["workflows/WestParentWorkflow.php:19"] }]
    });
    assert_eq!(conform("App\\WestParentWorkflow", parent(), &fixture("parent")), Ok(verdict));
}

#[test]
fn version_without_change_id() {
    let mut history = fixture("timer");
    let mut marker = version_marker("MQ==");
    marker["markerRecordedEventAttributes"]["details"].as_object_mut().unwrap().remove("change-id");
    insert(&mut history, "4", marker);
    assert_eq!(conform(TIMER, json!({}), &history), Err("The history event 100 MarkerRecorded needs a change ID and a version.".into()));
}

#[test]
fn version_without_value() {
    let mut history = fixture("timer");
    let mut marker = version_marker("MQ==");
    marker["markerRecordedEventAttributes"]["details"].as_object_mut().unwrap().remove("version");
    insert(&mut history, "4", marker);
    assert_eq!(conform(TIMER, json!({}), &history), Err("The history event 100 MarkerRecorded needs a change ID and a version.".into()));
}

#[test]
fn upsert_without_attributes() {
    let mut history = fixture("timer");
    insert(&mut history, "4", json!({"eventId": "100", "eventType": "EVENT_TYPE_UPSERT_WORKFLOW_SEARCH_ATTRIBUTES"}));
    assert_eq!(conform(TIMER, json!({}), &history), Err("The history event 100 UpsertWorkflowSearchAttributes has no search attributes.".into()));
}

#[test]
fn unknown_sdk_flag() {
    let mut history = fixture("timer");
    event(&mut history, "4")["workflowTaskCompletedEventAttributes"]["sdkMetadata"]["langUsedFlags"] = json!([9999]);
    assert_eq!(conform(TIMER, json!({}), &history), Err("The history event 4 WorkflowTaskCompleted has an unknown SDK flag 9999.".into()));
}

#[test]
fn reversed_side_effect_ids() {
    let mut history = fixture("money-transfer");
    let mut second = side_effect_marker();
    second["eventId"] = json!("101");
    second["markerRecordedEventAttributes"]["details"]["side-effect-id"]["payloads"][0]["data"] = json!("Mg==");
    second["markerRecordedEventAttributes"]["details"]["data"]["payloads"][0]["data"] = json!("Mg==");
    insert(&mut history, "4", second);
    insert(&mut history, "101", side_effect_marker());
    assert_eq!(conform("App\\TwoRecordedEffectsWorkflow", money(), &history), Ok(json!({"conforms": true, "tasks": 3})));
}

#[test]
fn duplicate_side_effect_ids() {
    let mut history = fixture("money-transfer");
    let mut second = side_effect_marker();
    second["eventId"] = json!("101");
    insert(&mut history, "4", side_effect_marker());
    insert(&mut history, "100", second);
    let verdict =
        json!({"conforms": false, "task": 1, "events": [101], "message": "The history event 101 must give the ID 2 and the result of the side effect."});
    assert_eq!(conform("App\\TwoRecordedEffectsWorkflow", money(), &history), Ok(verdict));
}

fn version_upsert() -> Value {
    json!({
        "eventId": "101", "eventType": "EVENT_TYPE_UPSERT_WORKFLOW_SEARCH_ATTRIBUTES",
        "upsertWorkflowSearchAttributesEventAttributes": {"searchAttributes": {"indexedFields": {
            "TemporalChangeVersion": {"metadata": {"encoding": "anNvbi9wbGFpbg=="}, "data": "WyJYLTEiXQ=="}
        }}}
    })
}

#[test]
fn generated_activity_id() {
    let mut history = fixture("money-transfer");
    event(&mut history, "5")["activityTaskScheduledEventAttributes"]["activityId"] = json!("west");
    assert_eq!(
        conform(MONEY, money(), &history),
        Ok(json!({
            "conforms": false, "task": 1, "events": [5],
            "message": "The workflow task 1 of the history sends other commands than the code.",
            "history": ["ExecuteActivity withdraw id west"], "code": [{ "command": "ExecuteActivity withdraw id 5", "at": ["workflows/MoneyTransferWorkflow.php:29"] }]
        }))
    );
}

#[test]
fn explicit_activity_id() {
    let mut history = first_activity("alpha");
    event(&mut history, "5")["activityTaskScheduledEventAttributes"]["activityId"] = json!("west");
    assert_eq!(
        conform("App\\Compatible\\East", json!({"arguments":[]}), &history),
        Ok(json!({
            "conforms": false, "task": 1, "events": [5],
            "message": "The workflow task 1 of the history sends other commands than the code.",
            "history": ["ExecuteActivity alpha id west"], "code": [{ "command": "ExecuteActivity alpha id east", "at": ["workflows/Compatible/East.php:18"] }]
        }))
    );
}

#[test]
fn explicit_child_id() {
    let mut history = first_activity("Shop");
    replace(
        &mut history,
        "5",
        "EVENT_TYPE_START_CHILD_WORKFLOW_EXECUTION_INITIATED",
        "startChildWorkflowExecutionInitiatedEventAttributes",
        json!({"workflowType":{"name":"Shop"}, "workflowId":"west"}),
    );
    assert_eq!(
        conform("App\\Compatible\\ShopEast", json!({}), &history),
        Ok(json!({
            "conforms": false, "task": 1, "events": [5],
            "message": "The workflow task 1 of the history sends other commands than the code.",
            "history": ["ExecuteChildWorkflow Shop id west"], "code": [{ "command": "ExecuteChildWorkflow Shop id east", "at": ["workflows/Compatible/ShopEast.php:15"] }]
        }))
    );
}

#[test]
fn generated_child_id() {
    let mut history = fixture("parent");
    event(&mut history, "5")["startChildWorkflowExecutionInitiatedEventAttributes"]["workflowId"] = json!("01a29d19-c3cf-7311-a50f-a53f24e10e13_2");
    assert_eq!(
        conform(PARENT, parent(), &history),
        Ok(json!({
            "conforms": false, "task": 1, "events": [5],
            "message": "The workflow task 1 of the history sends other commands than the code.",
            "history": ["ExecuteChildWorkflow Child id 01a29d19-c3cf-7311-a50f-a53f24e10e13_2"],
            "code": [{ "command": "ExecuteChildWorkflow Child id 01a29d19-c3cf-7311-a50f-a53f24e10e13_1", "at": ["workflows/ParentWorkflow.php:18"] }]
        }))
    );
}

#[test]
fn attempt_larger_than_the_field_allows_is_refused() {
    let mut history = fixture("money-transfer");
    event(&mut history, "12")["activityTaskStartedEventAttributes"]["attempt"] = json!(1_000_000_000_000u64);
    let message =
        "The history event 12 ActivityTaskStarted has the attempt 1000000000000, which is larger than 2147483647, the largest value of the field attempt.";

    assert_eq!(conform(MONEY, money(), &history), Err(message.to_string()));
}

#[test]
fn largest_attempt_reads_only_the_lost_attempts_that_the_world_allows() {
    let world = json!({ "arguments": ["A", "B", "ref", 10], "lostAttempts": 1 });
    let mut history = fixture("money-transfer");
    event(&mut history, "12")["activityTaskStartedEventAttributes"]["attempt"] = json!(2147483647);
    let verdict = json!({ "conforms": false, "task": 3, "events": [12], "message": "The number of lost attempts is 2, and lostAttempts is 1." });

    assert_eq!(conform(MONEY, world, &history), Ok(verdict));
}

#[test]
fn event_type_that_is_absent_or_not_ascii() {
    let mut absent = fixture("money-transfer");
    event(&mut absent, "12").as_object_mut().unwrap().remove("eventType");
    let mut accented = fixture("money-transfer");
    event(&mut accented, "12")["eventType"] = json!("ÉVÉNEMENT");

    assert_eq!(
        [conform(MONEY, money(), &absent), conform(MONEY, money(), &accented)],
        [Err("The history event 12 has no field eventType.".to_string()), Err("The history event 12 Événement is not supported.".to_string())]
    );
}

#[test]
fn trace_with_a_signal_event_without_a_message_is_refused() {
    let directory = twa::temp_directory("history-trace").unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    let trace = directory.join("trace.json");
    std::fs::write(&trace, r#"{"rule":"R","check":"R","passed":false,"verdict":"violated","message":null,"trace":[{"status":"running","events":[{"event":"lost","id":1},{"event":"signal"}],"commands":[]}],"engine":"run"}"#).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("replay").arg(project()).arg(SIGNAL).arg(&trace).output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stderr).unwrap()),
        (Some(2), "The step 1 of the trace file has a signal event without the field message.\n".to_string())
    );
}

#[test]
fn replay_over_the_budget_stops_at_the_memory_limit() {
    use std::os::unix::fs::PermissionsExt;

    let directory = twa::temp_directory("history-memory").unwrap();
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let checker = directory.join("bin/everystate");
    std::fs::write(&checker, "#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\nexec perl -e '$x = \"a\" x (300 * 1048576); sleep 2; print \"{\\\"status\\\":\\\"conforms\\\"}\"'\n").unwrap();
    std::fs::set_permissions(&checker, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(directory.join("options.json"), json!({ "arguments": ["A", "B", "ref", 10], "memory": 256 }).to_string()).unwrap();
    std::fs::write(directory.join("history.json"), fixture("money-transfer").to_string()).unwrap();
    let path = std::env::var("PATH").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("conform")
        .arg(project())
        .arg(MONEY)
        .arg(directory.join("model"))
        .arg(directory.join("options.json"))
        .arg(directory.join("history.json"))
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap().trim_end()),
        (
            Some(3),
            r#"{"verdict":"undetermined","message":"The check stopped at the memory limit of 256 MB. Give the option maxOperations or a smaller world."}"#
        )
    );
}

#[test]
fn time_limit_stops_the_check_of_a_history() {
    assert_eq!(
        conform(MONEY, json!({ "arguments": ["A", "B", "ref", 10], "seconds": 0 }), &fixture("money-transfer")),
        Ok(
            json!({ "verdict": "undetermined", "message": "The check stopped at the time limit of 0 seconds. Give the option maxOperations or a smaller world." })
        )
    );
}

#[test]
fn payload_number_outside_the_range_of_the_model_is_refused() {
    let mut history = fixture("money-transfer");
    event(&mut history, "7")["activityTaskCompletedEventAttributes"]["result"]["payloads"][0] =
        json!({ "metadata": { "encoding": "anNvbi9wbGFpbg==" }, "data": "MzAwMDAwMDAwMA==" });
    let message = "The history event 7 ActivityTaskCompleted contains the number 3000000000. The model has only integers from -2147483647 to 2147483647.";

    assert_eq!(conform(MONEY, money(), &history), Err(message.to_string()));
}

fn payment_that_fails(failure: &Value, kind: &str, result: &str) -> Value {
    let task = |id: u64, answer: Value| {
        let started = json!({ "scheduledEventId": id.to_string() });
        [
            json!({ "eventId": id.to_string(), "eventType": "EVENT_TYPE_WORKFLOW_TASK_SCHEDULED", "workflowTaskScheduledEventAttributes": {} }),
            json!({ "eventId": (id + 1).to_string(), "eventType": "EVENT_TYPE_WORKFLOW_TASK_STARTED", "workflowTaskStartedEventAttributes": started }),
            json!({ "eventId": (id + 2).to_string(), "eventType": "EVENT_TYPE_WORKFLOW_TASK_COMPLETED", "workflowTaskCompletedEventAttributes": started }),
            answer,
        ]
    };
    let payload = |text: &str| json!({ "payloads": [{ "metadata": { "encoding": "anNvbi9wbGFpbg==" }, "data": text }] });
    let name = kind.trim_start_matches("EVENT_TYPE_ACTIVITY_TASK_").to_lowercase().replace("timed_out", "timedOut");
    let attributes = format!("activityTask{}{}EventAttributes", name[..1].to_uppercase(), &name[1..]);
    let mut failed = json!({ "eventId": "7", "eventType": kind });
    failed[attributes] = json!({ "failure": failure, "scheduledEventId": "5", "startedEventId": "6" });
    let scheduled = json!({ "activityId": "5", "activityType": { "name": "pay" }, "input": payload("MQ=="), "workflowTaskCompletedEventId": "4" });
    let events = [json!({ "eventId": "1", "eventType": "EVENT_TYPE_WORKFLOW_EXECUTION_STARTED", "workflowExecutionStartedEventAttributes": {} })]
        .into_iter()
        .chain(task(2, json!({ "eventId": "5", "eventType": "EVENT_TYPE_ACTIVITY_TASK_SCHEDULED", "activityTaskScheduledEventAttributes": scheduled })))
        .chain([
            json!({ "eventId": "6", "eventType": "EVENT_TYPE_ACTIVITY_TASK_STARTED", "activityTaskStartedEventAttributes": { "scheduledEventId": "5", "attempt": 1 } }),
            failed,
        ])
        .chain(task(
            8,
            json!({ "eventId": "11", "eventType": "EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED", "workflowExecutionCompletedEventAttributes": { "result": payload(result), "workflowTaskCompletedEventId": "10" } }),
        ))
        .collect::<Vec<_>>();

    json!({ "events": events })
}

const KIND: &str = "App\\Failures\\ActivityKindWorkflow";

fn payment() -> Value {
    json!({ "results": { "pay": ["done"] }, "failures": { "pay": [{}] } })
}

#[test]
fn timeout_that_the_code_reads_conforms() {
    let failure =
        json!({ "message": "activity StartToClose timeout", "source": "Server", "timeoutFailureInfo": { "timeoutType": "TIMEOUT_TYPE_START_TO_CLOSE" } });
    let history = payment_that_fails(&failure, "EVENT_TYPE_ACTIVITY_TASK_TIMED_OUT", "InRpbWVvdXQi");

    assert_eq!(conform(KIND, payment(), &history), Ok(json!({ "conforms": true, "tasks": 2 })));
}

#[test]
fn application_failure_that_the_code_reads_conforms() {
    let failure = json!({ "message": "Declined: no", "source": "PHP_SDK", "applicationFailureInfo": { "type": "Declined" } });
    let history = payment_that_fails(&failure, "EVENT_TYPE_ACTIVITY_TASK_FAILED", "ImRlY2xpbmVkIg==");

    assert_eq!(conform(KIND, payment(), &history), Ok(json!({ "conforms": true, "tasks": 2 })));
}

#[test]
fn timeout_of_the_heartbeat_that_no_option_sets() {
    let failure = json!({ "message": "activity Heartbeat timeout", "source": "Server", "timeoutFailureInfo": { "timeoutType": "TIMEOUT_TYPE_HEARTBEAT" } });
    let history = payment_that_fails(&failure, "EVENT_TYPE_ACTIVITY_TASK_TIMED_OUT", "InRpbWVvdXQi");
    let message = "The model does not allow the workflow task 2 with: the failure \"activity Heartbeat timeout\" of pay.";

    assert_eq!(conform(KIND, payment(), &history), Ok(json!({ "conforms": false, "task": 2, "events": [7], "message": message })));
}
