use crate::engines::checked;
use crate::rules::verdicts;
use crate::support::{options, project};
use serde_json::{Value, json};
use twa::oracle::{Source, replay};
use twa::{Outcome, Project, Verdict};

const DROPPED: &str = "A run finishes, but no code waits for the promise of Workflow::await() or Workflow::awaitWithTimeout().";
const ENDLESS: &str = "A run of the workflow does not finish after a cancellation request.";

fn found(class: &str, settings: Value, check: &str) -> Outcome {
    let mut settings = settings;
    settings["standard"] = json!(true);
    checked(class, &settings, "model").unwrap().into_iter().find(|outcome| outcome.check == check).unwrap()
}

fn replayed(class: &str, settings: Value, outcome: &Outcome) -> (String, bool) {
    replay(&Project::open(&project()).unwrap(), class, &options(settings), json!(outcome.trace).as_array().unwrap(), Source::Model).unwrap()
}

fn waits(workflow: &str) -> Outcome {
    found(&format!("App\\Waits\\{workflow}"), json!({ "signals": { "ready": [[]] } }), "StandardAwaitsAreYielded")
}

fn cleanup(workflow: &str) -> Outcome {
    found(&format!("App\\AfterCancel\\{workflow}"), json!({ "cancellable": true }), "StandardCleanupRunsAfterCancel")
}

fn rejects(file: &str, line: u32) -> String {
    format!(
        "A cancelled scope rejects the command at workflows/AfterCancel/{file}.php:{line}, and the workflow ends with this error. Start the cleanup in Workflow::asyncDetached()."
    )
}

#[test]
fn dropped_condition() {
    let outcome = waits("DroppedAwaitWorkflow");

    assert_eq!(verdicts(&[outcome]), [("StandardAwaitsAreYielded", Verdict::Violated, false, Some(DROPPED))]);
}

#[test]
fn real_sdk_ends_the_run_with_the_dropped_condition() {
    let settings = json!({ "signals": { "ready": [[]] } });
    let (text, is_equal) = replayed("App\\Waits\\DroppedAwaitWorkflow", settings, &waits("DroppedAwaitWorkflow"));

    let expected = r#"App\Waits\DroppedAwaitWorkflow   replay
      1. start()
         -> the workflow returns "done"
         state: {"isReady":false}
status: completed"#;

    assert_eq!((text.as_str(), is_equal), (expected, true));
}

#[test]
fn dropped_group_of_conditions() {
    assert_eq!(waits("DroppedGroupWorkflow").verdict, Verdict::Violated);
}

#[test]
fn dropped_condition_with_a_timeout() {
    assert_eq!(waits("DroppedTimeoutWorkflow").verdict, Verdict::Violated);
}

#[test]
fn yielded_conditions() {
    assert_eq!(waits("YieldedAwaitWorkflow").verdict, Verdict::Holds);
}

#[test]
fn cleanup_in_the_cancelled_scope() {
    let outcome = cleanup("ScopedCleanupWorkflow");

    assert_eq!(verdicts(&[outcome]), [("StandardCleanupRunsAfterCancel", Verdict::Violated, false, Some(rejects("ScopedCleanupWorkflow", 29).as_str()))]);
}

#[test]
fn real_sdk_rejects_the_cleanup_in_the_cancelled_scope() {
    let (text, is_equal) = replayed("App\\AfterCancel\\ScopedCleanupWorkflow", json!({ "cancellable": true }), &cleanup("ScopedCleanupWorkflow"));

    let expected = r#"App\AfterCancel\ScopedCleanupWorkflow   replay
      1. start()
         -> ExecuteActivity bookHotel("Ann")
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
      2. a cancel request
         -> Cancel activity 1: bookHotel("Ann")
         -> the workflow is cancelled
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
status: cancelled"#;

    assert_eq!((text.as_str(), is_equal), (expected, true));
}

#[test]
fn cleanup_in_finally() {
    assert_eq!(cleanup("FinallyCleanupWorkflow").message, Some(rejects("FinallyCleanupWorkflow", 29)));
}

#[test]
fn cleanup_in_a_detached_scope() {
    assert_eq!(cleanup("DetachedCleanupWorkflow").verdict, Verdict::Holds);
}

#[test]
fn caught_rejection_of_the_cleanup() {
    assert_eq!(cleanup("CaughtRejectionWorkflow").verdict, Verdict::Holds);
}

#[test]
fn rejection_after_the_catch_of_an_inner_cancellation() {
    assert_eq!(cleanup("LateRejectionWorkflow").verdict, Verdict::Holds);
}

fn after_cancel(workflow: &str, settings: Value) -> Outcome {
    found(&format!("App\\AfterCancel\\{workflow}"), settings, "StandardFinishesAfterCancel")
}

#[test]
fn swallowed_cancellation() {
    let outcome = after_cancel("SwallowedCancellationWorkflow", json!({ "cancellable": true, "signals": { "ready": [[]] } }));

    assert_eq!(verdicts(&[outcome]), [("StandardFinishesAfterCancel", Verdict::Violated, false, Some(ENDLESS))]);
}

#[test]
fn real_sdk_waits_after_the_swallowed_cancellation() {
    let settings = json!({ "cancellable": true, "signals": { "ready": [[]] } });
    let outcome = after_cancel("SwallowedCancellationWorkflow", settings.clone());
    let (text, is_equal) = replayed("App\\AfterCancel\\SwallowedCancellationWorkflow", settings, &outcome);

    let expected = r#"App\AfterCancel\SwallowedCancellationWorkflow   replay
      1. start()
         -> NewTimer 1 (5 s, 0 ms)
         state: {"isReady":false}
      2. a cancel request
         -> Cancel timer 1
         state: {"isReady":false}
status: running"#;

    assert_eq!((text.as_str(), is_equal), (expected, true));
}

#[test]
fn cancellation_that_ends_the_run() {
    assert_eq!(after_cancel("ScopedCleanupWorkflow", json!({ "cancellable": true })).verdict, Verdict::Holds);
}

#[test]
fn run_engine_finds_the_swallowed_cancellation() {
    let settings = json!({ "cancellable": true, "signals": { "ready": [[]] }, "standard": true });
    let outcomes = checked("App\\AfterCancel\\SwallowedCancellationWorkflow", &settings, "run").unwrap();
    let outcome = outcomes.into_iter().find(|outcome| outcome.check == "StandardFinishesAfterCancel").unwrap();

    assert_eq!(verdicts(&[outcome]), [("StandardFinishesAfterCancel", Verdict::Violated, false, Some(ENDLESS))]);
}

const LOST_BY_THE_SDK: &str = "The cause is not in the workflow: its method ends, but the PHP SDK removes the completion when a cancellation request is in the same workflow task, and the run stays open.";

fn finishes_after_cancel(workflow: &str, settings: Value, engine: &str) -> Outcome {
    let outcomes = checked(&format!("App\\AfterCancel\\{workflow}"), &settings, engine).unwrap();

    outcomes.into_iter().find(|outcome| outcome.check == "StandardFinishesAfterCancel").unwrap()
}

fn cancelled_in_the_first_task(engine: &str) -> Outcome {
    let settings = json!({ "arguments": [false], "batchSize": 2, "cancellable": true, "standard": true });

    finishes_after_cancel("FirstTaskWorkflow", settings, engine)
}

fn swallowed_or_in_the_first_task(engine: &str) -> Outcome {
    let settings = json!({
        "arguments": { "ends": [false], "waits": [true] },
        "batchSize": 2,
        "cancellable": true,
        "signals": { "ready": [[]] },
        "standard": true
    });

    finishes_after_cancel("SwallowedOrFirstTaskWorkflow", settings, engine)
}

#[test]
fn cancellation_in_the_first_task_drops_the_completion() {
    let outcome = cancelled_in_the_first_task("model");

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.message, Some(format!("{ENDLESS} {LOST_BY_THE_SDK}")));
    assert_eq!(outcome.trace.len(), 1);
    assert_eq!(outcome.trace[0].events, json!([{ "event": "start", "arguments": [false] }, { "event": "cancel" }]));
    assert_eq!(outcome.trace[0].commands, json!([{ "command": "Ack" }, { "command": "Ack" }]));
    assert_eq!(outcome.values, ["cancellation request = true", "finished = false"]);
}

#[test]
fn real_sdk_drops_the_completion_after_a_cancellation_in_the_first_task() {
    let outcome = cancelled_in_the_first_task("run");

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.message, Some(format!("{ENDLESS} {LOST_BY_THE_SDK}")));
    assert_eq!(outcome.trace.len(), 1);
    assert_eq!(outcome.trace[0].events, json!([{ "event": "start", "arguments": [false] }, { "event": "cancel" }]));
    assert_eq!(outcome.trace[0].commands, json!([{ "command": "Ack" }, { "command": "Ack" }]));
    assert_eq!(outcome.values, ["cancellation request = true", "finished = false"]);
}

#[test]
fn cancellation_that_the_workflow_swallows_is_the_cause() {
    let outcome = swallowed_or_in_the_first_task("model");

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.message.as_deref(), Some(ENDLESS));
    assert_eq!(outcome.trace[0].events[0]["arguments"], json!("waits"));
}

#[test]
fn real_sdk_shows_the_cancellation_that_the_workflow_swallows() {
    let outcome = swallowed_or_in_the_first_task("run");

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.message.as_deref(), Some(ENDLESS));
    assert_eq!(outcome.trace[0].events[0]["arguments"], json!("waits"));
}

const SKIPPED: &str = "A compensation fails, and the Saga does not start the compensations after it. Call Saga::setContinueWithError(true).";

fn failing_compensation() -> Value {
    json!({ "failures": { "reserveCar": ["full"], "cancelFlight": ["down"] } })
}

fn compensations(workflow: &str) -> Outcome {
    found(&format!("App\\Compensations\\{workflow}"), failing_compensation(), "StandardCompensationsAllStart")
}

#[test]
fn compensation_that_stops_the_saga() {
    let outcome = compensations("StoppedCompensationWorkflow");

    assert_eq!(verdicts(&[outcome]), [("StandardCompensationsAllStart", Verdict::Violated, false, Some(SKIPPED))]);
}

#[test]
fn real_sdk_does_not_start_the_other_compensation() {
    let outcome = compensations("StoppedCompensationWorkflow");
    let (text, is_equal) = replayed("App\\Compensations\\StoppedCompensationWorkflow", failing_compensation(), &outcome);
    let expected = r#"App\Compensations\StoppedCompensationWorkflow   replay
      1. start()
         -> ExecuteActivity reserveCar("Ann")
         state: []
      2. the failure "full" of reserveCar
         -> ExecuteActivity cancelFlight("1", "Ann")
         state: []
      3. the failure "down" of cancelFlight
         -> the workflow fails: down
         state: []
status: failed"#;

    assert_eq!((text.as_str(), is_equal), (expected, true));
}

#[test]
fn saga_that_continues_with_an_error() {
    assert_eq!(compensations("ContinuedCompensationWorkflow").verdict, Verdict::Holds);
}

#[test]
fn saga_with_parallel_compensations() {
    assert_eq!(compensations("ParallelCompensationWorkflow").verdict, Verdict::Holds);
}
