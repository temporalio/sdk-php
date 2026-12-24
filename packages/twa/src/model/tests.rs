use super::Model;
use super::cases::{Cases, sort};
use super::checker::{CHECKER_OUTPUT, Finished};
use super::outcome::Outcome;
use super::places::repeated;
use crate::children::{self};
use crate::error::Result;
use crate::options::ModelOptions;
use crate::project::Project;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

fn positions(class: &str, settings: Value) -> Value {
    let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
    json!(Model::convert(&project, class, &serde_json::from_value(settings).unwrap()).unwrap().positions)
}

#[test]
fn evaluation_error_of_the_checker_is_not_a_memory_limit() {
    use std::os::unix::process::ExitStatusExt;
    let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
    let model = Model::convert(&project, "App\\TimerWorkflow", &ModelOptions::default()).unwrap();
    let directory = children::directory("evaluation").unwrap();
    let stdout = directory.join(CHECKER_OUTPUT);
    std::fs::write(&stdout, r#"{"status":"error","message":"Evaluation of F exceeded the maximum recursion depth."}"#).unwrap();
    let output = Finished { status: std::process::ExitStatus::from_raw(255 << 8), stdout, stderr: vec![] };
    let message =
        "Evaluation of F exceeded the maximum recursion depth.\nThis is an error of the model checker. Report it together with the workflow and the options.";
    let report = model.report(&Ok(output), true);
    children::remove(&directory);

    assert_eq!(report, Some(json!({ "status": "error", "message": message })));
}

#[test]
fn trace_of_a_minimum_version_start_names_the_minimum_version() {
    let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php/audit/inputs")).unwrap();
    let options = ModelOptions { minimum_versions: Some("StandardStarts_tick".into()), ..serde_json::from_value(json!({"standard": true})).unwrap() };
    let directory = children::directory("minimum").unwrap();
    let outcomes = Cases::convert(&project, "Example\\Inputs\\Paced", &options).unwrap().check(&directory).unwrap();
    children::remove(&directory);

    assert_eq!(
        crate::report::report("Example\\Inputs\\Paced", &options, &outcomes),
        "Example\\Inputs\\Paced   engine: model\n  holds         StandardStarts_tick\n      1. start() with the minimum version of each getVersion() call\n         -> ExecuteActivity tick() at src/Paced.php:22\n\n1 checks: 1 hold, 0 violated, 0 undetermined, 0 vacuous, 0 errors"
    );
}

#[test]
fn activity_calls_keep_their_lines() {
    assert_eq!(
        positions("App\\MoneyTransferWorkflow", json!({ "arguments": ["A", "B", "ref", 10] })),
        json!({
            "ExecuteActivity withdraw": ["workflows/MoneyTransferWorkflow.php:29"],
            "ExecuteActivity deposit": ["workflows/MoneyTransferWorkflow.php:30"],
            "CompleteWorkflow ": ["workflows/MoneyTransferWorkflow.php:27"]
        })
    );
}

#[test]
fn repeated_operation_of_two_lines_has_no_place() {
    let places = ["src/Pay.php:12".to_string(), "src/Pay.php:20".to_string()];
    let positions = [("NewTimer ".to_string(), places.to_vec()), ("ExecuteActivity pay".to_string(), places[1..].to_vec())].into();
    let operations = [("timer", ""), ("activity", "pay"), ("timer", ""), ("activity", "pay")];

    assert_eq!(repeated(&operations, &positions), Some("timer, pay in Pay.php:20".to_string()));
}

#[test]
fn repeated_operation_of_vendor_code_has_no_place() {
    let positions = [("NewTimer ".to_string(), vec!["vendor/acme/lib/Wait.php:12".to_string()])].into();

    assert_eq!(repeated(&[("timer", ""), ("timer", "")], &positions), Some("timer".to_string()));
}

#[test]
fn a_timer_keeps_its_line() {
    assert_eq!(
        positions("App\\TimerWorkflow", json!({})),
        json!({ "NewTimer ": ["workflows/TimerWorkflow.php:20"], "CompleteWorkflow ": ["workflows/TimerWorkflow.php:22"] })
    );
}

#[test]
fn a_child_workflow_and_its_signal_keep_their_lines() {
    assert_eq!(
        positions("App\\ParentWorkflow", json!({ "arguments": ["Ann"], "results": { "Child": ["Ann: go"] } })),
        json!({
            "PhpError BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow or signal method named \"run\"": ["workflows/ParentWorkflow.php:18"],
            "ExecuteChildWorkflow Child": ["workflows/ParentWorkflow.php:18"],
            "PhpError BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow method named \"unblock\"": ["workflows/ParentWorkflow.php:19"],
            "SignalExternalWorkflow unblock": ["workflows/ParentWorkflow.php:19"],
            "CompleteWorkflow ": ["workflows/ParentWorkflow.php:21"]
        })
    );
}

#[test]
fn a_side_effect_keeps_its_line() {
    assert_eq!(
        positions("App\\RecordedEffectWorkflow", json!({ "arguments": ["A", "B", "ref", 10] })),
        json!({
            "SideEffect ": ["workflows/RecordedEffectWorkflow.php:29"],
            "ExecuteActivity withdraw": ["workflows/RecordedEffectWorkflow.php:30"],
            "ExecuteActivity deposit": ["workflows/RecordedEffectWorkflow.php:31"],
            "CompleteWorkflow ": ["workflows/RecordedEffectWorkflow.php:27"]
        })
    );
}

#[test]
fn continue_as_new_keeps_its_line() {
    assert_eq!(
        positions("App\\ContinueAsNewWorkflow", json!({ "arguments": [1, 2] })),
        json!({
            "ExecuteActivity process": ["workflows/ContinueAsNewWorkflow.php:18"],
            "CompleteWorkflow ": ["workflows/ContinueAsNewWorkflow.php:21"],
            "ContinueAsNew ContinueAsNew": ["workflows/ContinueAsNewWorkflow.php:24"]
        })
    );
}

#[test]
fn a_throw_keeps_its_line_for_its_class() {
    assert_eq!(positions("App\\MessageWorkflow", json!({})), json!({ "CompleteWorkflow RuntimeException": ["workflows/MessageWorkflow.php:16"] }));
}

fn one_check_per_run(model: &Model, directory: &Path) -> Result<Vec<Outcome>> {
    model.save(directory)?;
    model.outcomes(directory, HashMap::new())
}

fn compare(name: &str, class: &str, settings: Value) {
    let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
    let cases = Cases::convert(&project, class, &serde_json::from_value(settings).unwrap()).unwrap();
    let directory = crate::children::directory(name).unwrap();

    let scheduled = cases.check(&directory.join("scheduled")).unwrap();
    let mut alone = one_check_per_run(&cases.world, &directory.join("alone")).unwrap();
    for (name, model) in &cases.cases {
        alone.extend(one_check_per_run(model, &directory.join("alone").join(name)).unwrap());
    }
    sort(&mut alone, &cases.order);
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(serde_json::to_value(&scheduled).unwrap(), serde_json::to_value(&alone).unwrap());
}

#[test]
fn scheduled_checks_give_the_outcomes_of_one_check_per_run() {
    compare(
        "unbounded",
        "App\\MoneyTransferWorkflow",
        json!({
            "arguments": ["A", "B", "ref", 10],
            "failures": { "deposit": ["closed"], "withdraw": ["no funds"] },
            "standard": true,
            "rules": {
                "NoPanic": { "never": { "status": "stuck" } },
                "NeverFails": { "never": { "status": "failed" } },
                "NeverCompletes": { "never": { "status": "completed" } },
                "FailedDeposit": { "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } },
                "CancelledDeposit": { "when": { "condition": { "cancelled": "deposit" }, "then": { "status": "cancelled" } } },
                "Completes": { "eventually": { "status": "completed" } },
                "Continues": { "reachable": { "status": "continued" } },
                "Fails": { "reachable": { "status": "failed" } },
                "DepositWorks": { "given": { "failures": { "deposit": [] } }, "never": { "failed": "deposit" } },
                "WithdrawWorks": { "given": { "failures": { "withdraw": [] } }, "never": { "status": "completed" } }
            }
        }),
    );
}

#[test]
fn scheduled_bounded_checks_give_the_outcomes_of_one_check_per_run() {
    compare(
        "bounded",
        "App\\MoneyTransferWorkflow",
        json!({
            "arguments": ["A", "B", "ref", 10],
            "failures": { "deposit": ["closed"] },
            "maxOperations": 1,
            "standard": { "given": { "failures": { "deposit": [] } } },
            "rules": {
                "Completes": { "eventually": { "status": "completed" } },
                "Deposits": { "leadsTo": { "from": { "started": "deposit" }, "to": { "completed": "deposit" } } },
                "NoPanic": { "never": { "status": "stuck" } },
                "NeverFails": { "never": { "status": "failed" } }
            }
        }),
    );
}

#[test]
fn checks_that_one_witness_answers_share_its_report() {
    let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "rules": {
            "Withdraws": { "reachable": { "started": "withdraw" } },
            "AlsoWithdraws": { "reachable": { "started": "withdraw" } },
            "Deposits": { "reachable": { "started": "deposit" } }
        }
    });
    let model = Model::convert(&project, "App\\MoneyTransferWorkflow", &serde_json::from_value(settings).unwrap()).unwrap();
    let directory = crate::children::directory("shared").unwrap();
    model.save(&directory).unwrap();

    let answers = model.started(&directory, false, model.checks.iter().filter_map(|check| check.started.as_deref().map(|name| (check, name))).collect());
    std::fs::remove_dir_all(&directory).unwrap();

    assert!(Rc::ptr_eq(&answers["Withdraws"], &answers["AlsoWithdraws"]));
}

#[test]
fn scheduled_operation_starts_give_the_outcomes_of_one_check_per_run() {
    compare("starts", "App\\TripBookingWorkflow", json!({ "arguments": ["Anna"], "failures": {}, "standard": true }));
}
