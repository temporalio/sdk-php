use crate::support::{options, project};
use serde_json::{Value, json};
use std::process::Command;
use twa::oracle::{Host, Source, replay};

fn check(class: &str, settings: Value) -> String {
    let output = checked(class, settings);

    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

fn run_text(class: &str, settings: Value) -> String {
    let project = twa::Project::open(&project()).unwrap();
    let mut options = options(settings.clone());
    let outcomes = crate::engines::checked(class, &settings, "run").unwrap();
    options.arguments = outcomes[0].start_arguments(&project, class, &options).unwrap();

    format!("{}\n", twa::report(class, &options, &outcomes))
}

fn checked(class: &str, settings: Value) -> std::process::Output {
    let directory = project().join("../../target/report").join(std::thread::current().name().unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let options = directory.join("options.json");
    std::fs::write(&options, settings.to_string()).unwrap();

    Command::new(env!("CARGO_BIN_EXE_twa")).args(["check", "--text"]).arg(project()).arg(class).arg(directory).arg(options).output().unwrap()
}

#[test]
fn failed_deposit() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "failures": { "deposit": ["closed"] },
        "rules": { "Ends": { "eventually": "finished" }, "NeverFails": { "never": { "status": "failed" } } }
    });

    assert_eq!(
        check("App\\MoneyTransferWorkflow", settings),
        r#"App\MoneyTransferWorkflow
  holds         Ends
  violated      NeverFails: The rule NeverFails is violated.
      In the last state of the trace: status = failed
      1. start("A", "B", "ref", 10)
         -> ExecuteActivity withdraw("A", "ref", 10) at workflows/MoneyTransferWorkflow.php:29
      2. the result null of withdraw
         -> ExecuteActivity deposit("B", "ref", 10) at workflows/MoneyTransferWorkflow.php:30
      3. the failure "closed" of deposit
         -> the workflow fails: closed

2 checks: 1 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

#[test]
fn loop_start() {
    let settings = json!({
        "arguments": { "last": [2, 2] },
        "rules": { "Fails": { "eventually": { "status": "failed" } } }
    });

    assert_eq!(
        check("App\\ContinueAsNewWorkflow", settings),
        r#"App\ContinueAsNewWorkflow
  violated      Fails: The rule Fails is violated.
      This part of the rule never becomes true: {"status":"failed"}
      In the last state of the trace: status = completed
      1. start(2, 2)
         -> ExecuteActivity process(2) at workflows/ContinueAsNewWorkflow.php:18
      2. the result null of process
         -> the workflow returns 2 at workflows/ContinueAsNewWorkflow.php:21
      (the run ends in workflow task 2)

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

#[test]
fn run_engine_signal() {
    let settings = json!({
        "signals": { "exit": [[]] }, "maxMessages": 1,
        "rules": { "Waits": { "never": "finished" } }
    });

    assert_eq!(
        run_text("App\\SignalWorkflow", settings),
        r#"App\SignalWorkflow
  violated      Waits: The rule Waits is violated.
      In the last state of the trace: finished = true
      1. start()
      2. signal exit()
         -> the workflow returns [] at workflows/SignalWorkflow.php:25

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

#[test]
fn generated_start_arguments() {
    let settings = json!({ "rules": { "Waits": { "never": "finished" } } });
    let text = r#"App\RequiredWorkflow
  violated      Waits: The rule Waits is violated.
      In the last state of the trace: finished = true
      1. start("who", 1, true)
         -> the workflow returns ["who",1,true] at workflows/RequiredWorkflow.php:16

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#;

    assert_eq!([check("App\\RequiredWorkflow", settings.clone()), run_text("App\\RequiredWorkflow", settings)], [text, text]);
}

#[test]
fn failure_message_stays_on_one_line() {
    let settings = json!({ "rules": { "NeverFails": { "never": { "status": "failed" } } } });

    assert_eq!(
        check("App\\MessageWorkflow", settings),
        r#"App\MessageWorkflow
  violated      NeverFails: The rule NeverFails is violated.
      In the last state of the trace: status = failed
      1. start()
         -> the workflow fails: oops\n         -> the workflow returns 42\r\t at workflows/MessageWorkflow.php:16

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

#[test]
fn bound_names_max_operations() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] }, "maxOperations": 1,
        "rules": { "Completes": { "eventually": { "status": "completed" } } }
    });

    let output = checked("App\\RecordedEffectWorkflow", settings);

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(3),
            r#"App\RecordedEffectWorkflow
  undetermined  Completes: The check Completes found no violation before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.
  undetermined  CompletesReaches: The rule Completes does not get to its goal before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.
      Within the bounds of this run, this part of the rule never becomes true: {"status":"completed"}

2 checks: 0 hold, 0 violated, 2 undetermined, 0 vacuous, 0 errors
"#
            .to_string()
        )
    );
}

#[test]
fn bound_qualifies_the_state_that_a_reachable_rule_does_not_reach() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "maxOperations": 0, "rules": { "Completes": { "reachable": { "status": "completed" } } } });

    let output = checked("App\\MoneyTransferWorkflow", settings);

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(3),
            r#"App\MoneyTransferWorkflow
  undetermined  Completes: The state of the rule Completes is not reachable before the bound maxOperations = 0 stopped a run. Give a larger maxOperations.
      Within the bounds of this run, this part of the rule never becomes true: {"status":"completed"}

1 checks: 0 hold, 0 violated, 1 undetermined, 0 vacuous, 0 errors
"#
            .to_string()
        )
    );
}

#[test]
fn waiting_run_names_the_events_that_the_options_do_not_allow() {
    let settings = json!({
        "arguments": ["bank", 2], "signals": { "withdraw": [["A", "ref-1", 10]] }, "maxMessages": 1,
        "rules": { "Deposits": { "eventually": { "started": "deposit" } } }
    });

    assert_eq!(
        check("App\\MoneyBatchWorkflow", settings),
        r#"App\MoneyBatchWorkflow
  violated      Deposits: The rule Deposits is violated.
      This part of the rule never becomes true: {"started":"deposit"}
      In the last state of the trace: started(deposit) = false
      1. start("bank", 2)
      2. signal withdraw("A", "ref-1", 10)
         -> ExecuteActivity withdraw("A", "ref-1", 10) at workflows/MoneyBatchWorkflow.php:44
      3. the result null of withdraw
      (after workflow task 3 the run stays in this state for ever. The options do not allow more than maxMessages = 1 signals and updates or a cancel request to end the wait)

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

#[test]
fn cancel_names_the_cancelled_operation() {
    let settings = json!({ "arguments": ["Ann"], "failures": { "composeGreeting": ["busy"] }, "rules": { "NeverDone": { "never": "finished" } } });

    assert_eq!(
        check("App\\CancellationScopeWorkflow", settings),
        r#"App\CancellationScopeWorkflow
  violated      NeverDone: The rule NeverDone is violated.
      In the last state of the trace: finished = true
      1. start("Ann")
         -> ExecuteActivity composeGreeting("Hello", "Ann") at workflows/CancellationScopeWorkflow.php:39
         -> ExecuteActivity composeGreeting("Bye", "Ann") at workflows/CancellationScopeWorkflow.php:39
         -> ExecuteActivity composeGreeting("Hola", "Ann") at workflows/CancellationScopeWorkflow.php:39
      2. the result "composeGreeting" of composeGreeting
         -> Cancel activity 2: composeGreeting("Bye", "Ann")
         -> Cancel activity 3: composeGreeting("Hola", "Ann")
      3. the failure "busy" of composeGreeting
         -> the workflow fails: busy

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

#[test]
fn nexus_operation_starts_and_gets_a_cancel() {
    let settings = json!({
        "results": { "greet": ["Hi"] },
        "rules": { "Ends": { "always": { "implies": [{ "status": "completed" }, { "not": { "cancelled": "greet" } }] } } }
    });

    assert_eq!(
        check("App\\Nexus\\WaitCompletedWorkflow", settings),
        r#"App\Nexus\WaitCompletedWorkflow
  violated      Ends: The rule Ends is violated.
      In the last state of the trace: status = completed, cancelled(greet) = true
      1. start()
         -> ExecuteNexusOperation greet("Ann") at workflows/Nexus/CancelledNexus.php:23
         -> GetNexusOperationStarted
         -> NewTimer 3 (1 s, 0 ms) at workflows/Nexus/CancelledNexus.php:29
      2. timer 3 fires
         -> Cancel Nexus operation 1: greet("Ann")
         -> Cancel the start of Nexus operation 1
      3. greet starts, the result "Hi" of greet
         -> the workflow returns ["Hi"] at workflows/Nexus/WaitCompletedWorkflow.php:18

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
    );
}

fn failed_deposit_counterexample() -> (Value, Value) {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "failures": { "deposit": ["closed"] },
        "rules": { "NeverFails": { "never": { "status": "failed" } } },
    });
    let outcomes = crate::engines::checked("App\\MoneyTransferWorkflow", &settings, "model").unwrap();

    (serde_json::to_value(&outcomes[0]).unwrap(), settings)
}

fn trace(outcome: &Value) -> &[Value] {
    outcome["trace"].as_array().unwrap()
}

fn replayed(outcome: &Value, settings: &Value) -> (String, bool) {
    let project = twa::Project::open(&project()).unwrap();

    replay(&project, "App\\MoneyTransferWorkflow", &options(settings.clone()), trace(outcome), Source::Model).unwrap()
}

const FAILED_DEPOSIT_REPLAY: &str = r#"App\MoneyTransferWorkflow   replay
      1. start("A", "B", "ref", 10)
         -> ExecuteActivity withdraw("A", "ref", 10)
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
      2. the result null of withdraw
         -> ExecuteActivity deposit("B", "ref", 10)
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
      3. the failure "closed" of deposit
         -> the workflow fails: closed
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
status: failed"#;

#[test]
fn model_counterexample_replays() {
    let (outcome, settings) = failed_deposit_counterexample();

    assert_eq!(
        replayed(&outcome, &settings),
        (
            r#"App\MoneyTransferWorkflow   replay
      1. start("A", "B", "ref", 10)
         -> ExecuteActivity withdraw("A", "ref", 10)
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
      2. the result null of withdraw
         -> ExecuteActivity deposit("B", "ref", 10)
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
      3. the failure "closed" of deposit
         -> the workflow fails: closed
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
status: failed"#
                .to_string(),
            true
        )
    );
}

#[test]
fn replay_starts_the_workflow_with_the_arguments_of_the_trace() {
    let (outcome, _) = failed_deposit_counterexample();

    assert_eq!(replayed(&outcome, &json!({})), (FAILED_DEPOSIT_REPLAY.to_string(), true));
}

#[test]
fn replay_starts_the_workflow_with_the_arguments_of_a_run_trace() {
    let (_, settings) = failed_deposit_counterexample();
    let outcomes = crate::engines::checked("App\\MoneyTransferWorkflow", &settings, "run").unwrap();

    let outcome = serde_json::to_value(&outcomes[0]).unwrap();
    let project = twa::Project::open(&project()).unwrap();

    assert_eq!(
        replay(&project, "App\\MoneyTransferWorkflow", &options(json!({})), trace(&outcome), Source::Run).unwrap(),
        (FAILED_DEPOSIT_REPLAY.to_string(), true)
    );
}

#[test]
fn replay_gives_the_side_effect_values_of_a_run_trace() {
    let outcome = json!({
        "trace": [
            { "status": "running", "events": [{ "event": "start" }], "commands": [{ "command": "Ack" }] },
            {
                "status": "running", "events": [{ "event": "signal", "message": { "withdraw": ["B", "r", 5] } }],
                "commands": [{ "args": ["B", "r", 5], "command": "ExecuteActivity", "id": 1, "name": "withdraw", "wait": false }, { "command": "Ack" }]
            },
            {
                "status": "running", "events": [{ "event": "reply", "id": 1, "ok": true, "value": null }],
                "commands": [
                    { "command": "SideEffect", "id": 2, "value": 7 },
                    { "args": ["A", 7, 5], "command": "ExecuteActivity", "id": 3, "name": "deposit", "wait": false }
                ]
            },
            { "status": "completed", "events": [{ "event": "reply", "id": 3, "ok": true, "value": null }], "commands": [{ "command": "CompleteWorkflow", "id": 4, "result": null }] }
        ]
    });
    let project = twa::Project::open(&project()).unwrap();

    assert_eq!(
        replay(&project, "App\\MoneyBatchWorkflow", &options(json!({ "arguments": ["A", 1] })), trace(&outcome), Source::Run).unwrap(),
        (
            r#"App\MoneyBatchWorkflow   replay
      1. start("A", 1)
         state: {"account":"Temporal\\Internal\\Workflow\\ActivityProxy","references":[],"balance":0,"count":0}
      2. signal withdraw("B", "r", 5)
         -> ExecuteActivity withdraw("B", "r", 5)
         state: {"account":"Temporal\\Internal\\Workflow\\ActivityProxy","references":[],"balance":0,"count":0}
      3. the result null of withdraw
         -> SideEffect 7
         -> ExecuteActivity deposit("A", 7, 5)
         state: {"account":"Temporal\\Internal\\Workflow\\ActivityProxy","references":{"r":true},"balance":5,"count":1}
      4. the result null of deposit
         -> the workflow returns null
         state: {"account":"Temporal\\Internal\\Workflow\\ActivityProxy","references":{"r":true},"balance":5,"count":1}
status: completed"#
                .to_string(),
            true
        )
    );
}

#[test]
fn replay_uses_the_minimum_version_of_an_old_start() {
    let outcome = json!({
        "trace": [{
            "status": "completed", "events": [{ "event": "start", "old": true }],
            "commands": [{ "command": "Ack" }, { "command": "CompleteWorkflow", "id": 2, "result": -1 }]
        }]
    });
    let project = twa::Project::open(&project()).unwrap();

    assert_eq!(
        replay(&project, "App\\Semantics\\VersionWorkflow", &options(json!({})), trace(&outcome), Source::Model).unwrap(),
        (
            "App\\Semantics\\VersionWorkflow   replay\n      1. start() with the minimum version of each getVersion() call\n         -> the workflow returns -1\n         state: []\nstatus: completed"
                .to_string(),
            true
        )
    );
}

#[test]
fn run_engine_refuses_an_older_sdk() {
    let directory = twa::temp_directory("older-sdk").unwrap();
    std::fs::create_dir_all(directory.join("vendor")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{ "autoload": { "psr-4": { "App\\": "src/" } } }"#).unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::copy(project().join("workflows/TimerWorkflow.php"), directory.join("src/TimerWorkflow.php")).unwrap();
    let older =
        "<?php namespace Temporal\\Internal\\Declaration\\WorkflowInstance; final class SignalQueueItem { public string $name; public object $values; }";
    std::fs::write(directory.join("vendor/autoload.php"), older).unwrap();
    let error = Host::start(&directory, "App\\TimerWorkflow", twa::Arguments::List(vec![])).err();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        error.map(|error| error.to_string()),
        Some("The PHP worker of the tool needs temporal/sdk 2.22 or later, but the project has no temporal/sdk or an older one. Install the version of temporal/sdk that this package belongs to.".into())
    );
}

#[test]
fn replay_of_a_changed_command() {
    let (mut outcome, settings) = failed_deposit_counterexample();
    outcome["trace"][1]["commands"][0]["name"] = json!("refund");

    assert_eq!(
        replayed(&outcome, &settings),
        (
            r#"App\MoneyTransferWorkflow   replay
      1. start("A", "B", "ref", 10)
         -> ExecuteActivity withdraw("A", "ref", 10)
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
      2. the result null of withdraw
         -> ExecuteActivity deposit("B", "ref", 10)
         state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
The real worker sends other commands in the workflow task 2.
  the trace: [{"args":["B","ref",10],"command":"ExecuteActivity","id":2,"name":"refund","wait":false}]
  the real worker: [{"args":["B","ref",10],"command":"ExecuteActivity","id":2,"name":"deposit","wait":false}]"#
                .to_string(),
            false
        )
    );
}

#[test]
fn options_without_checks_give_the_standard_checks() {
    let output = checked("App\\SignalWorkflow", json!({}));
    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(1),
            r#"App\SignalWorkflow
  violated      StandardCanFinish: No run of the workflow finishes.
      This part of the rule never becomes true: "finished"
  violated      StandardFinishes: A run of the workflow does not finish when each signal and update of the world arrives.
      1. start()
      (after workflow task 1 the run stays in this state for ever. The options do not allow a signal or an update or a cancel request to end the wait)
  holds         StandardNoOpenOperationAtTheEnd
  holds         StandardNoPhpError
  holds         StandardHandlersFinishAtTheEnd
  holds         StandardAwaitsAreYielded

6 checks: 4 hold, 2 violated, 0 undetermined, 0 vacuous, 0 errors
"#
            .to_string()
        )
    );
}

const WITHOUT_DELIVERIES: &str = r#"App\SignalWorkflow
  violated      Completes: The state of the rule Completes is not reachable. The world permits no signal addName. Give the option "signals": {"addName": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments. The world permits no signal exit. Give the option "signals": {"exit": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments.
      This part of the rule never becomes true: {"status":"completed"}

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#;

fn without_deliveries() -> Value {
    json!({ "signals": { "exit": [] }, "rules": { "Completes": { "reachable": { "status": "completed" } } } })
}

#[test]
fn unreachable_state_names_the_messages_that_the_world_does_not_deliver() {
    let output = checked("App\\SignalWorkflow", without_deliveries());

    assert_eq!((output.status.code(), String::from_utf8(output.stdout).unwrap()), (Some(1), WITHOUT_DELIVERIES.to_string()));
}

#[test]
fn run_engine_names_the_messages_that_the_world_does_not_deliver() {
    assert_eq!(run_text("App\\SignalWorkflow", without_deliveries()), WITHOUT_DELIVERIES);
}

#[test]
fn vacuous_rule_fails_the_check() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "rules": { "FailedRunWithdraws": { "when": { "condition": { "status": "failed" }, "then": { "completed": "withdraw" } } } }
    });

    let output = checked("App\\MoneyTransferWorkflow", settings);

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(1),
            r#"App\MoneyTransferWorkflow
  holds         FailedRunWithdraws
  vacuous       FailedRunWithdrawsApplies: The condition of the rule FailedRunWithdraws never holds: {"status":"failed"}. Give the options that make it hold: "signals", "failures", "results" or "cancellable" for more events, or a larger "maxOperations".
      This part of the rule never becomes true: {"status":"failed"}

2 checks: 1 hold, 0 violated, 0 undetermined, 1 vacuous, 0 errors
"#
            .to_string()
        )
    );
}

#[test]
fn standard_false_without_rules_is_an_error() {
    let output = checked("App\\SignalWorkflow", json!({ "standard": false }));
    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap()),
        (Some(2), String::new(), "The options give no check. Give a rule, or remove the option \"standard\": false.\n".to_string())
    );
}

fn missing(class: &str, settings: Value, message: &str) {
    let output = checked(class, settings.clone());

    assert_eq!((output.status.code(), String::from_utf8(output.stderr).unwrap()), (Some(2), format!("{message}\n")));
    assert_eq!(crate::engines::checked(class, &settings, "run").unwrap_err().to_string(), message);
}

#[test]
fn missing_result_name() {
    missing(
        "App\\MoneyTransferWorkflow",
        json!({"results":{"MoneyTransfer.deposit":[null]}}),
        "The workflow has no activity or child workflow MoneyTransfer.deposit in the option results. Change or remove MoneyTransfer.deposit. Available names: deposit, withdraw.",
    );
}

#[test]
fn missing_failure_name() {
    missing(
        "App\\MoneyTransferWorkflow",
        json!({"failures":{"depost":["closed"]}}),
        "The workflow has no activity or child workflow depost in the option failures. Change depost to deposit. Available names: deposit, withdraw.",
    );
}

#[test]
fn missing_rule_operation() {
    missing(
        "App\\MoneyTransferWorkflow",
        json!({"rules":{"Refunds":{"reachable":{"started":"refund"}}}}),
        "The workflow has no activity or child workflow refund in the rule Refunds. Change or remove refund. Available names: deposit, withdraw.",
    );
}

#[test]
fn missing_signal() {
    missing(
        "App\\SignalWorkflow",
        json!({"signals":{"ext":[[]]}}),
        "The workflow has no signal ext in the option signals. Change ext to exit. Available names: addName, exit.",
    );
}

#[test]
fn query_used_as_signal() {
    missing(
        "App\\Run\\QueryWorkflow",
        json!({"signals":{"done":[[]]}}),
        "The workflow has no signal done in the option signals. Change or remove done. Available names: finish.",
    );
}

#[test]
fn missing_update() {
    missing(
        "App\\UpdateWorkflow",
        json!({"updates":{"addd":[[1]]}}),
        "The workflow has no update addd in the option updates. Change addd to add. Available names: add.",
    );
}

#[test]
fn missing_property() {
    missing(
        "App\\SignalWorkflow",
        json!({"rules":{"Exits":{"always":{"equals":[{"property":["ext"]},{"value":false}]}}}}),
        "The workflow has no property ext in the rule Exits. Change ext to exit. Available names: exit, input.",
    );
}

#[test]
fn missing_rule_message() {
    missing(
        "App\\SignalWorkflow",
        json!({"rules":{"Stops":{"reachable":{"equals":[{"received":"stop"},{"value":1}]}}}}),
        "The workflow has no signal or update stop in the rule Stops. Change or remove stop. Available names: addName, exit.",
    );
}

#[test]
fn missing_rule_update() {
    missing(
        "App\\UpdateWorkflow",
        json!({"rules":{"Stops":{"reachable":{"equals":[{"acceptedUpdates":"stop"},{"value":1}]}}}}),
        "The workflow has no update stop in the rule Stops. Change or remove stop. Available names: add.",
    );
}

#[test]
fn assumptions_in_the_text_report() {
    let rules = json!({ "Done": { "reachable": { "equals": [{ "result": [] }, { "value": "done" }] } } });
    let output = checked("App\\Run\\ConfigFunctionWorkflow", json!({ "arguments": ["name"], "rules": rules }));
    let assumption = |line: u32| {
        format!(
            "  The function config() in ConfigFunctionWorkflow.php:{line} has no source in the project. The model takes its result as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error.\n"
        )
    };

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(0),
            format!(
                "App\\Run\\ConfigFunctionWorkflow\n  holds         Done\n\nAssumptions:\n{}{}\n1 checks: 1 hold, 0 violated, 0 undetermined, 0 vacuous, 0 errors\n",
                assumption(18),
                assumption(19)
            )
        )
    );
}

fn tool(name: &str, arguments: &[&str], files: &[(&str, String)]) -> (Option<i32>, String, String) {
    let directory = twa::temp_directory(name).unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    for (file, text) in files {
        std::fs::write(directory.join(file), text).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).current_dir(&directory).output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
}

fn failed_deposit_check(name: &str, class: &str) -> (Option<i32>, String, String) {
    let (_, settings) = failed_deposit_counterexample();

    tool(name, &["check", project().to_str().unwrap(), class, "model", "options.json"], &[("options.json", settings.to_string())])
}

#[test]
fn check_outcome_names_its_class() {
    let failure = json!({ "class": "ActivityFailure", "message": "", "previous": { "class": "ApplicationFailure", "message": "closed", "previous": null } });
    let outcome = json!([{
        "class": "App\\MoneyTransferWorkflow",
        "rule": "NeverFails",
        "check": "NeverFails",
        "passed": false,
        "verdict": "violated",
        "message": "The rule NeverFails is violated.",
        "values": ["status = failed"],
        "trace": [
            {
                "status": "running",
                "events": [{ "arguments": ["A", "B", "ref", 10], "event": "start" }],
                "commands": [
                    { "args": ["A", "ref", 10], "at": ["workflows/MoneyTransferWorkflow.php:29"], "command": "ExecuteActivity", "id": 1, "name": "withdraw", "wait": false },
                    { "command": "Ack" }
                ]
            },
            {
                "status": "running",
                "events": [{ "event": "reply", "id": 1, "ok": true, "value": null }],
                "commands": [{ "args": ["B", "ref", 10], "at": ["workflows/MoneyTransferWorkflow.php:30"], "command": "ExecuteActivity", "id": 2, "name": "deposit", "wait": false }]
            },
            {
                "status": "failed",
                "events": [{ "error": failure, "event": "reply", "id": 2, "ok": false }],
                "commands": [{ "command": "CompleteWorkflow", "failure": failure, "id": 3 }]
            }
        ],
    }]);

    assert_eq!(
        failed_deposit_check("class", "\\app\\moneytransferworkflow"),
        (Some(1), format!("{}\n", serde_json::to_string_pretty(&outcome).unwrap()), String::new())
    );
}

fn trip_booking_starts(starts: &str, verdict: &str, part: &str, summary: &str) -> String {
    let mut expected = String::from(
        "App\\TripBookingWorkflow
  holds         StandardCanFinish
  holds         StandardFinishes
  holds         StandardNoOpenOperationAtTheEnd
  holds         StandardNoPhpError
  holds         StandardHandlersFinishAtTheEnd
  holds         StandardStarts_reserveCar
",
    );
    for (compensation, booking) in [("cancelCar", Some("bookHotel")), ("cancelHotel", Some("bookFlight")), ("cancelFlight", None)] {
        expected.push_str(&format!("  {verdict:<14}StandardStarts_{compensation}: {}\n", starts.replace("<name>", compensation)));
        expected.push_str(&format!("      {part}: {{\"started\":\"{compensation}\"}}\n"));
        if let Some(booking) = booking {
            expected.push_str(&format!("  holds         StandardStarts_{booking}\n"));
        }
    }
    expected.push_str(&format!("  holds         StandardCompensationsAllStart\n\n12 checks: {summary}\n"));
    expected
}

#[test]
fn compensation_that_no_run_starts_without_failures_is_undetermined() {
    let output = checked("App\\TripBookingWorkflow", json!({}));

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(3),
            trip_booking_starts(
                "No run starts <name> in a world without failures. Give the option \"failures\", for example {\"failures\": {\"reserveCar\": [\"failed\"], \"bookHotel\": [\"failed\"], \"bookFlight\": [\"failed\"]}}, or run `twa audit`, which gives a failure to each operation.",
                "undetermined",
                "Within the bounds of this run, this part of the rule never becomes true",
                "9 hold, 0 violated, 3 undetermined, 0 vacuous, 0 errors"
            )
        )
    );
}

#[test]
fn compensation_that_no_run_starts_with_given_failures_is_violated() {
    let output = checked("App\\TripBookingWorkflow", json!({ "failures": {} }));

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(1),
            trip_booking_starts(
                "No run starts <name>.",
                "violated",
                "This part of the rule never becomes true",
                "9 hold, 3 violated, 0 undetermined, 0 vacuous, 0 errors"
            )
        )
    );
}
