use crate::support::project;
use serde_json::{Value, json};
use std::process::Command;

fn check(class: &str, settings: Value) -> String {
    let output = checked(class, settings);

    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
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
        r#"App\MoneyTransferWorkflow   engine: model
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
        r#"App\ContinueAsNewWorkflow   engine: model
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
        "engine": "run", "signals": { "exit": [[]] }, "maxMessages": 1,
        "rules": { "Waits": { "never": "finished" } }
    });

    assert_eq!(
        check("App\\SignalWorkflow", settings),
        r#"App\SignalWorkflow   engine: run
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
    for engine in ["model", "run"] {
        let settings = json!({ "engine": engine, "rules": { "Waits": { "never": "finished" } } });

        assert_eq!(
            check("App\\RequiredWorkflow", settings),
            format!(
                r#"App\RequiredWorkflow   engine: {engine}
  violated      Waits: The rule Waits is violated.
      In the last state of the trace: finished = true
      1. start("who", 1, true)
         -> the workflow returns ["who",1,true] at workflows/RequiredWorkflow.php:16

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
            )
        );
    }
}

#[test]
fn failure_message_stays_on_one_line() {
    let settings = json!({ "rules": { "NeverFails": { "never": { "status": "failed" } } } });

    assert_eq!(
        check("App\\MessageWorkflow", settings),
        r#"App\MessageWorkflow   engine: model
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
            r#"App\RecordedEffectWorkflow   engine: model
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
            r#"App\MoneyTransferWorkflow   engine: model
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
        r#"App\MoneyBatchWorkflow   engine: model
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
        r#"App\CancellationScopeWorkflow   engine: model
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
        r#"App\Nexus\WaitCompletedWorkflow   engine: model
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
        "engine": "model"
    });
    let outcomes = crate::engines::checked("App\\MoneyTransferWorkflow", &settings, "model").unwrap();

    (serde_json::to_value(&outcomes[0]).unwrap(), settings)
}

fn replayed(file: &Value, settings: &Value) -> (String, bool) {
    let project = twa::Project::open(&project()).unwrap();

    twa::replay(&project, "App\\MoneyTransferWorkflow", &crate::support::options(settings.clone()), file, None).unwrap()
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

    assert_eq!(replayed(&serde_json::to_value(&outcomes[0]).unwrap(), &json!({})), (FAILED_DEPOSIT_REPLAY.to_string(), true));
}

#[test]
fn replay_gives_the_side_effect_values_of_a_run_trace() {
    let outcome = json!({
        "rule": "Done", "check": "Done", "passed": false, "verdict": "violated", "message": "The rule Done is violated.", "engine": "run",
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
        twa::replay(&project, "App\\MoneyBatchWorkflow", &crate::support::options(json!({ "arguments": ["A", 1] })), &outcome, None).unwrap(),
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
        "rule": "Done", "check": "Done", "passed": false, "verdict": "violated", "message": "The rule Done is violated.", "engine": "model",
        "trace": [{
            "status": "completed", "events": [{ "event": "start", "old": true }],
            "commands": [{ "command": "Ack" }, { "command": "CompleteWorkflow", "id": 2, "result": -1 }]
        }]
    });
    let project = twa::Project::open(&project()).unwrap();

    assert_eq!(
        twa::replay(&project, "App\\Semantics\\VersionWorkflow", &crate::support::options(json!({})), &outcome, None).unwrap(),
        (
            "App\\Semantics\\VersionWorkflow   replay\n      1. start() with the minimum version of each getVersion() call\n         -> the workflow returns -1\n         state: []\nstatus: completed"
                .to_string(),
            true
        )
    );
}

fn replay_error(file: Value) -> Option<String> {
    let project = twa::Project::open(&project()).unwrap();

    twa::replay(&project, "App\\MoneyTransferWorkflow", &crate::support::options(json!({})), &file, None).err().map(|error| error.to_string())
}

fn selection_error(file: Value, check: Option<&str>) -> Option<String> {
    let project = twa::Project::open(&project()).unwrap();

    twa::replay(&project, "App\\MoneyTransferWorkflow", &crate::support::options(json!({})), &file, check).err().map(|error| error.to_string())
}

fn two_traced_outcomes() -> (Value, Value) {
    let (outcome, settings) = failed_deposit_counterexample();
    let mut other = outcome.clone();
    other["check"] = json!("Other");
    let holds = json!({ "rule": "Ends", "check": "Ends", "verdict": "holds", "trace": [] });

    (json!([holds, outcome, other]), settings)
}

#[test]
fn replay_of_a_list_takes_its_only_outcome_with_a_trace() {
    let (outcome, settings) = failed_deposit_counterexample();
    let holds = json!({ "rule": "Ends", "check": "Ends", "verdict": "holds", "trace": [] });

    assert_eq!(replayed(&json!([holds, outcome]), &settings), (FAILED_DEPOSIT_REPLAY.to_string(), true));
}

#[test]
fn replay_takes_the_outcome_of_the_given_check() {
    let (file, settings) = two_traced_outcomes();
    let project = twa::Project::open(&project()).unwrap();
    let replayed = twa::replay(&project, "App\\MoneyTransferWorkflow", &crate::support::options(settings), &file, Some("NeverFails")).unwrap();

    assert_eq!(replayed, (FAILED_DEPOSIT_REPLAY.to_string(), true));
}

#[test]
fn replay_of_a_list_with_two_traces_asks_for_a_check() {
    let (file, _) = two_traced_outcomes();

    assert_eq!(
        selection_error(file, None),
        Some("The file contains 2 outcomes with a trace. Give --check <name>. Outcomes with a trace: NeverFails, Other.".into())
    );
}

#[test]
fn replay_of_an_absent_check_lists_the_checks_with_a_trace() {
    let (file, _) = two_traced_outcomes();

    assert_eq!(
        selection_error(file, Some("Missing")),
        Some("The file has no outcome of the check Missing. Give --check <name>. Outcomes with a trace: NeverFails, Other.".into())
    );
}

#[test]
fn replay_of_a_list_without_a_trace_tells_why() {
    let file = json!([{ "rule": "Ends", "check": "Ends", "verdict": "holds", "trace": [] }]);

    assert_eq!(
        selection_error(file, None),
        Some("No outcome of the file has a trace, because a check that holds and a check that finds no run have no trace. Check a rule that a run breaks, and give its outcome.".into())
    );
}

#[test]
fn replay_of_an_absent_check_in_a_list_without_a_trace_tells_why() {
    let file = json!([{ "rule": "Ends", "check": "Ends", "verdict": "holds", "trace": [] }]);

    assert_eq!(
        selection_error(file, Some("Missing")),
        Some("The file has no outcome of the check Missing. No outcome of the file has a trace, because a check that holds and a check that finds no run have no trace. Check a rule that a run breaks, and give its outcome.".into())
    );
}

#[test]
fn replay_of_one_outcome_with_another_check_lists_its_check() {
    let (outcome, _) = failed_deposit_counterexample();

    assert_eq!(
        selection_error(outcome, Some("Missing")),
        Some("The file has no outcome of the check Missing. Give --check <name>. Outcomes with a trace: NeverFails.".into())
    );
}

#[test]
fn replay_reads_the_output_of_check_from_standard_input() {
    let (file, settings) = two_traced_outcomes();
    let directory = twa::temp_directory("replay-stdin").unwrap();
    std::fs::write(directory.join("options.json"), settings.to_string()).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["replay", "--check", "NeverFails"])
        .arg(project())
        .arg("App\\MoneyTransferWorkflow")
        .arg("/dev/stdin")
        .arg(directory.join("options.json"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), file.to_string().as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!((output.status.code(), String::from_utf8(output.stdout).unwrap()), (Some(0), format!("{FAILED_DEPOSIT_REPLAY}\n")));
}

#[test]
fn replay_refuses_an_outcome_without_a_trace() {
    assert_eq!(
        replay_error(json!({ "rule": "NeverFails", "verdict": "holds" })),
        Some("The outcome has no trace. Give one outcome of `check` whose trace is not empty.".into())
    );
}

#[test]
fn replay_tells_why_a_violated_existence_check_has_no_trace() {
    assert_eq!(
        replay_error(json!({
            "rule": "Greeting", "check": "Greeting", "passed": false, "verdict": "violated", "message": "The state of the rule Greeting is not reachable.",
            "unreached": { "status": "completed" }, "trace": [], "engine": "model"
        })),
        Some("The outcome Greeting has no trace, because no run reaches the state that the check looks for. Give an outcome that has a trace.".into())
    );
}

#[test]
fn replay_tells_why_a_check_that_holds_has_no_trace() {
    assert_eq!(
        replay_error(
            json!({ "rule": "NeverFails", "check": "NeverFails", "passed": true, "verdict": "holds", "message": null, "trace": [], "engine": "model" })
        ),
        Some("The outcome NeverFails has no trace, because no run breaks the check. Give an outcome that has a trace.".into())
    );
}

#[test]
fn replay_gives_no_reason_for_an_empty_trace_without_evidence() {
    let (mut outcome, _) = failed_deposit_counterexample();
    outcome["trace"] = json!([]);

    assert_eq!(replay_error(outcome), Some("The outcome NeverFails has no trace. Give an outcome that has a trace.".into()));
}

#[test]
fn replay_names_the_key_of_a_value_of_a_wrong_type() {
    let (outcome, settings) = failed_deposit_counterexample();
    let changed = |path: &str, value: Value| {
        let mut changed = outcome.clone();
        *changed.pointer_mut(path).unwrap() = value;
        replay_error(changed)
    };
    let refused = |problem: &str| Some(format!("{problem} Give one outcome of `check` whose trace is not empty."));
    let mut without_check = outcome.clone();
    without_check.as_object_mut().unwrap().remove("check");
    let mut extra = outcome.clone();
    extra["comment"] = json!(1);

    assert_eq!(
        (
            [
                changed("/trace", json!([1])),
                changed("/rule", json!(7)),
                changed("/passed", json!("xx")),
                changed("/verdict", json!("xx")),
                changed("/message", json!(true)),
                changed("/values", json!([1])),
                changed("/engine", json!("xx")),
                changed("/trace/1/events/0/event", json!("fire")),
                changed("/trace/1/commands/0/command", json!(3)),
                replay_error(without_check),
            ],
            replayed(&extra, &settings).1
        ),
        (
            [
                refused("The key trace[0] of the outcome is not valid: invalid type: integer `1`, expected struct Step."),
                refused("The key rule of the outcome is not valid: invalid type: integer `7`, expected a string."),
                refused("The key passed of the outcome is not valid: invalid type: string \"xx\", expected a boolean."),
                refused(
                    "The key verdict of the outcome is not valid: unknown variant `xx`, expected one of `holds`, `violated`, `vacuous`, `undetermined`, `possible`, `error`."
                ),
                refused("The key message of the outcome is not valid: invalid type: boolean `true`, expected a string."),
                refused("The key values[0] of the outcome is not valid: invalid type: integer `1`, expected a string."),
                refused("The key engine of the outcome is not valid: unknown variant `xx`, expected `model` or `run`."),
                refused(
                    "The key trace[1].events[0].event of the outcome is not valid: unknown variant `fire`, expected one of `start`, `signal`, `update`, `cancel`, `reply`, `lost`, `choice`."
                ),
                refused("The key trace[1].commands[0].command of the outcome is not valid: invalid type: integer `3`, expected string or map."),
                refused("The outcome is not valid: missing field `check`."),
            ],
            true
        )
    );
}

#[test]
fn replay_without_php_names_the_program() {
    let (outcome, settings) = failed_deposit_counterexample();
    let directory = std::env::temp_dir().join(format!("twa-report-{}-without-php", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("outcome.json"), outcome.to_string()).unwrap();
    std::fs::write(directory.join("options.json"), settings.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["replay", project().to_str().unwrap(), "App\\MoneyTransferWorkflow", "outcome.json", "options.json"])
        .current_dir(&directory)
        .env("PATH", &directory)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap()),
        (
            Some(2),
            String::new(),
            "The tool needs PHP to run the workflow code, but the program php is not on PATH. Install PHP 8.2 or later and put the program php on PATH.\n"
                .to_string()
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
    std::fs::write(directory.join("options.json"), r#"{ "engine": "run" }"#).unwrap();
    let output =
        Command::new(env!("CARGO_BIN_EXE_twa")).args(["check", ".", "App\\TimerWorkflow", "model", "options.json"]).current_dir(&directory).output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap()),
        (
            Some(2),
            String::new(),
            "The PHP worker of the tool needs temporal/sdk 2.22 or later, but the project has no temporal/sdk or an older one. Install the version of temporal/sdk that this package belongs to.\n".to_string()
        )
    );
}

#[test]
fn replay_refuses_a_value_that_is_not_an_outcome() {
    assert_eq!(
        replay_error(json!("trace")),
        Some("The file does not contain an outcome of `check`. Give one outcome of `check` whose trace is not empty.".into())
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
            r#"App\SignalWorkflow   engine: model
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

fn unreachable_without_deliveries(engine: &str) -> (Option<i32>, String) {
    let settings = json!({ "signals": { "exit": [] }, "rules": { "Completes": { "reachable": { "status": "completed" } } }, "engine": engine });

    let output = checked("App\\SignalWorkflow", settings);

    (output.status.code(), String::from_utf8(output.stdout).unwrap())
}

#[test]
fn unreachable_state_names_the_messages_that_the_world_does_not_deliver() {
    assert_eq!(
        unreachable_without_deliveries("model"),
        (
            Some(1),
            r#"App\SignalWorkflow   engine: model
  violated      Completes: The state of the rule Completes is not reachable. The world permits no signal addName. Give the option "signals": {"addName": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments. The world permits no signal exit. Give the option "signals": {"exit": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments.
      This part of the rule never becomes true: {"status":"completed"}

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
            .to_string()
        )
    );
}

#[test]
fn run_engine_names_the_messages_that_the_world_does_not_deliver() {
    assert_eq!(
        unreachable_without_deliveries("run"),
        (
            Some(1),
            r#"App\SignalWorkflow   engine: run
  violated      Completes: The state of the rule Completes is not reachable. The world permits no signal addName. Give the option "signals": {"addName": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments. The world permits no signal exit. Give the option "signals": {"exit": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments.
      This part of the rule never becomes true: {"status":"completed"}

1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
"#
            .to_string()
        )
    );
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
            r#"App\MoneyTransferWorkflow   engine: model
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

fn missing(class: &str, mut settings: Value, message: &str) {
    for engine in ["model", "run"] {
        settings["engine"] = json!(engine);
        let output = checked(class, settings.clone());
        assert_eq!((output.status.code(), String::from_utf8(output.stderr).unwrap()), (Some(2), format!("{message}\n")), "{engine}");
    }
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
    let output = checked("App\\Run\\ConfigFunctionWorkflow", json!({ "arguments": ["name"], "engine": "model", "rules": rules }));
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
                "App\\Run\\ConfigFunctionWorkflow   engine: model\n  holds         Done\n\nAssumptions:\n{}{}\n1 checks: 1 hold, 0 violated, 0 undetermined, 0 vacuous, 0 errors\n",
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
        "engine": "model"
    }]);

    assert_eq!(
        failed_deposit_check("class", "\\app\\moneytransferworkflow"),
        (Some(1), format!("{}\n", serde_json::to_string_pretty(&outcome).unwrap()), String::new())
    );
}

#[test]
fn replay_refuses_an_outcome_of_another_class() {
    let outcome = json!({ "class": "App\\SignalWorkflow", "check": "Ends", "verdict": "violated", "trace": [{ "status": "running", "events": [{ "event": "start" }], "commands": [] }] });

    assert_eq!(
        tool("other-class", &["replay", project().to_str().unwrap(), "App\\MoneyTransferWorkflow", "outcome.json"], &[("outcome.json", outcome.to_string())]),
        (
            Some(2),
            String::new(),
            "The outcome belongs to the class App\\SignalWorkflow, not to the class App\\MoneyTransferWorkflow. Give the class App\\SignalWorkflow.\n"
                .to_string()
        )
    );
}

#[test]
fn replay_refuses_a_class_key_without_a_class_name() {
    let replayed = |index: usize, class: Value| {
        let outcome = json!({ "class": class, "check": "Ends", "verdict": "violated", "trace": [{ "status": "running", "events": [{ "event": "start" }], "commands": [] }] });
        tool(
            &format!("class-key-{index}"),
            &["replay", project().to_str().unwrap(), "App\\MoneyTransferWorkflow", "outcome.json"],
            &[("outcome.json", outcome.to_string())],
        )
    };
    let refused = (
        Some(2),
        String::new(),
        "The key class of the outcome is not a text with a class name. Give the name of the workflow class, for example \"class\": \"App\\\\MoneyTransferWorkflow\".\n".to_string(),
    );

    assert_eq!(
        [json!(1), json!(true), json!(1.5), json!({}), json!([]), Value::Null, json!("")]
            .into_iter()
            .enumerate()
            .map(|(index, class)| replayed(index, class))
            .collect::<Vec<_>>(),
        vec![refused; 7]
    );
}

#[test]
fn replay_accepts_an_outcome_without_the_class() {
    let (_, stdout, _) = failed_deposit_check("without-class", "App\\MoneyTransferWorkflow");
    let mut outcome = serde_json::from_str::<Value>(&stdout).unwrap()[0].take();
    outcome.as_object_mut().unwrap().remove("class").unwrap();
    let (_, settings) = failed_deposit_counterexample();

    assert_eq!(
        tool(
            "without-class",
            &["replay", project().to_str().unwrap(), "App\\MoneyTransferWorkflow", "outcome.json", "options.json"],
            &[("outcome.json", outcome.to_string()), ("options.json", settings.to_string())]
        ),
        (
            Some(0),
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
status: failed
"#
            .to_string(),
            String::new()
        )
    );
}

fn trip_booking_starts(starts: &str, verdict: &str, part: &str, summary: &str) -> String {
    let mut expected = String::from(
        "App\\TripBookingWorkflow   engine: model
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
