use crate::support::{OUT_OF_MEMORY, wait_until};
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use twa::{ModelOptions, Outcome, Project};

const NO_PROGRESS: &str = "The check stopped at the wall time limit, because the model checker used almost no processor time. Stop other programs on this computer, then run the command again.";
const NO_CHECKER: &str = "The check stopped at the memory limit of 8 MB before the model checker started. Give a memory limit of at least 256 MB.";
const SAMPLED: &str = " 50 sampled runs to the depth 2048 found no violation.";
const ADVICE: &str = " Give the option maxOperations or a smaller world.";
const STAYS_OPEN: &str = "A run of the workflow does not finish when each signal and update of the world arrives.";
const CANNOT_FINISH_WITHOUT_DELIVER: &str = "No run of the workflow finishes in the world of the audit. The world does not hold the signal deliver.";
const RUN_LIMIT_FOR_A_LOADED_MAC: &str = "600";

pub fn audit(arguments: &[&str]) -> (Option<i32>, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").args(arguments).output().unwrap();
    (output.status.code(), report(&output.stdout))
}

fn report(stdout: &[u8]) -> Value {
    let mut report: Value = serde_json::from_slice(stdout).unwrap();
    for class in report["classes"].as_array_mut().unwrap() {
        class.as_object_mut().unwrap().remove("seconds");
        let name = class["class"].clone();
        for outcome in class["outcomes"].as_array_mut().unwrap() {
            outcome.as_object_mut().unwrap().remove("trace");
            assert_eq!(outcome.as_object_mut().unwrap().remove("class"), Some(name.clone()));
        }
    }
    report["summary"].as_object_mut().unwrap().remove("seconds");
    report
}

pub fn fake_checker(bin: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;

    std::fs::create_dir_all(bin).unwrap();
    std::fs::write(bin.join("everystate"), script).unwrap();
    std::fs::set_permissions(bin.join("everystate"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn holds(name: &str) -> Value {
    json!({"rule": name, "check": name, "passed": true, "verdict": "holds", "message": null})
}

fn empty_world() -> Value {
    json!({"arguments": [], "results": {}, "failures": {}, "signals": {}, "updates": {}})
}

fn open_after(messages: usize) -> Value {
    let message = format!(
        "A run is still open after the bound maxMessages = {messages} stopped the messages. A larger maxMessages helps only when a fixed number of messages ends the run."
    );

    stopped("StandardFinishes", &message)
}

fn stopped(name: &str, message: &str) -> Value {
    json!({"rule": name, "check": name, "passed": false, "verdict": "undetermined", "message": message})
}

fn forever(message: &str, events: usize) -> Value {
    let stopped_at_the_limit = |name: &str| stopped(name, message);
    json!({
        "classes": [
            {
                "class": "Example\\Loop\\Forever", "file": "src/Forever.php", "findings": [],
                "outcomes": [
                    stopped_at_the_limit("StandardCanFinish"),
                    stopped_at_the_limit("StandardFinishes"),
                    stopped_at_the_limit("StandardNoOpenOperationAtTheEnd"),
                    stopped_at_the_limit("StandardNoPhpError"),
                    stopped_at_the_limit("StandardHandlersFinishAtTheEnd"),
                    stopped_at_the_limit("StandardStarts_pick")
                ],
                "maxOperations": 8, "batchSize": events,
                "world": {"arguments": [], "results": {"pick": [{"name": "Zero", "value": 0}, {"name": "Nine", "value": 9}]}, "failures": {"pick": [{}]}, "signals": {}, "updates": {}},
                "uncovered": ["each case of Example\\Loop\\Digit between its first and its last case"]
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 0, "violated": 0, "undetermined": 6}
    })
}

fn checked(project: &str, class: &str, options: Value, output: &str) -> Vec<Outcome> {
    let project = Project::open(&Path::new("tests/php/audit").join(project)).unwrap();
    let options: ModelOptions = serde_json::from_value(options).unwrap();
    twa::check(&project, class, &options, &Path::new("target").join(output)).unwrap()
}

fn verdicts(class: &str, options: Value) -> Vec<(String, Value, Value)> {
    let outcomes = checked("types", class, options, &format!("audit-types/{}", class.replace('\\', "/")));
    outcomes.iter().map(|outcome| (outcome.check.clone(), json!(outcome.verdict), json!(outcome.message))).collect()
}

#[test]
fn audit_reports_the_whole_project() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit", "target/audit"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Clean", "file": "src/Clean.php", "findings": [],
                "outcomes": [
                    holds("StandardCanFinish"),
                    holds("StandardFinishes"),
                    holds("StandardNoOpenOperationAtTheEnd"),
                    holds("StandardNoPhpError"),
                    holds("StandardHandlersFinishAtTheEnd")
                ],
                "maxOperations": 8, "batchSize": 2, "world": empty_world(), "uncovered": []
            },
            {
                "class": "Example\\Pending", "file": "src/Pending.php",
                "findings": [{"class": "Example\\Pending", "construct": "Temporal\\Workflow::executeActivity()", "reason": "dropped promise", "message": "The workflow does not wait for it, so its error is lost and it can stop when the workflow ends. Use yield.", "possible": false, "file": "src/Pending.php", "line": 24, "column": 20, "start": 403, "end": 500, "chain": ["Example\\Pending::run"]}],
                "outcomes": [
                    holds("StandardCanFinish"),
                    holds("StandardFinishes"),
                    {
                        "rule": "StandardNoOpenOperationAtTheEnd", "check": "StandardNoOpenOperationAtTheEnd",
                        "passed": false, "verdict": "violated", "message": "A run finishes with an open operation.",
                        "values": ["finished = true", "open operation = true"]
                    },
                    holds("StandardNoPhpError"),
                    holds("StandardHandlersFinishAtTheEnd"),
                    holds("StandardStarts_send")
                ],
                "maxOperations": 8, "batchSize": 2, "world": {"arguments": [], "results": {"send": [0, 1]}, "failures": {"send": [{}]}, "signals": {}, "updates": {}}, "uncovered": ["other int values"]
            },
            {
                "class": "Example\\Refused", "file": "src/Refused.php", "findings": [], "outcomes": [],
                "error": "Unsupported variable argument of the built-in function similar_text(), which the model does not know in Refused.php:18."
            }
        ],
        "summary": {"classes": 3, "checked": 2, "refused": 1, "findings": 1, "violated": 1, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(1), expected));
}

#[test]
fn audit_text_shows_each_class_with_the_checks_that_do_not_hold() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--text", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit", "target/audit-text"])
        .output()
        .unwrap();
    let expected = r#"Example\Clean   src/Clean.php
  World: start()
  Not covered: nothing
  5 checks hold
Example\Pending   src/Pending.php
  World: start(); send returns 0 or 1 or fails
  Not covered: other int values
  finding: Workflow code uses Temporal\Workflow::executeActivity() (dropped promise) in src/Pending.php:24.
  violated      StandardNoOpenOperationAtTheEnd: A run finishes with an open operation.
      In the last state of the trace: finished = true, open operation = true
      1. start()
         -> ExecuteActivity send() at src/Pending.php:24
         -> the workflow returns 1 at src/Pending.php:26
  5 checks hold
Example\Refused   src/Refused.php
  refused: Unsupported variable argument of the built-in function similar_text(), which the model does not know in Refused.php:18.

3 classes: 2 checked, 1 refused, 1 findings, 1 violated, 0 undetermined
"#;
    assert_eq!((output.status.code(), String::from_utf8(output.stdout).unwrap()), (Some(1), expected.to_string()));
}

fn text_of(project: &str, output: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "--text", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, project, output]).output().unwrap();

    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn audit_text_groups_equal_claims_and_equal_library_calls() {
    let undetermined = |name: &str, claims: &str, lines: &[u32]| {
        let assumptions: String = lines
            .iter()
            .map(|line| {
                format!(
                    "  assumption: The function config() in {name}.php:{line} has its source in an if statement, and the tool does not read it. The model takes its result as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error.\n"
                )
            })
            .collect();
        format!(
            "Example\\Claims\\{name}   src/{name}.php\n  World: start()\n  Not covered: nothing\n  undetermined  StandardNoPhpError: No run raises a PHP error that the model knows. The check holds if {claims}.\n  4 checks hold\n{assumptions}"
        )
    };
    let holds = |name: &str| format!("Example\\Claims\\{name}   src/{name}.php\n  World: start()\n  Not covered: nothing\n  5 checks hold\n");
    let expected = [
        holds("Discounts"),
        undetermined("Orders", "the call of config() in Orders.php:16 raises no PHP error", &[16]),
        undetermined(
            "Payments",
            "the call of config() in Payments.php:16 raises no PHP error and the call of config() in Payments.php:17 raises no PHP error",
            &[16, 17],
        ),
        holds("Prices"),
        "\n2 checks StandardNoPhpError hold if the call of config() raises no PHP error.\n".into(),
        "The model did not run these library calls in 2 classes: rate().\n".into(),
        "4 classes: 4 checked, 0 refused, 0 findings, 0 violated, 2 undetermined\n".into(),
    ];

    assert_eq!(text_of("tests/php/audit/claims", "target/audit-claims-text"), expected.concat());
}

#[test]
fn audit_gives_the_file_and_the_line_of_each_library_call() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/claims", "target/audit-library-calls"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let calls: Vec<&Value> = report["classes"].as_array().unwrap().iter().map(|class| &class["libraryCalls"]).collect();
    let call = |file: &str, line: u32| json!({ "call": "rate()", "file": file, "line": line });

    assert_eq!(
        calls,
        [&json!([call("src/Discounts.php", 16), call("src/Discounts.php", 17)]), &Value::Null, &Value::Null, &json!([call("src/Prices.php", 16)])]
    );
}

#[test]
fn audit_text_names_the_signal_that_the_world_does_not_hold() {
    let expected = r#"Example\Absent\OpenOrder   src/OpenOrder.php
  World: start(); signal pay()
  Not covered: the signal submitCustomer
  undetermined  StandardCanFinish: No run of the workflow finishes in the world of the audit. The world does not hold the signal submitCustomer.
      Within the bounds of this run, this part of the rule never becomes true: "finished"
  undetermined  StandardFinishes: A run of the workflow does not finish in the world of the audit. The world does not hold the signal submitCustomer.
      1. start()
      (after workflow task 1 the run stays in this state for ever. The options do not allow a cancel request to end the wait)
  4 checks hold

1 classes: 1 checked, 0 refused, 0 findings, 0 violated, 2 undetermined
"#;

    assert_eq!(text_of("tests/php/audit/absent", "target/audit-absent-text"), expected);
}

#[test]
fn audit_text_shows_each_assumption_of_a_class_one_time() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--text", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/found", "target/audit-assumption-text"])
        .output()
        .unwrap();
    let expected = r#"Example\Found\Clock   src/Clock.php
  World: start()
  Not covered: nothing
  finding: Workflow code uses time() (wall clock) in src/Clock.php:11.
  5 checks hold
  assumption: The tool does not know the result of time() in Clock.php:11. It takes the result as a value that the model does not know.

1 classes: 1 checked, 0 refused, 1 findings, 0 violated, 0 undetermined
"#;

    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn audit_of_eight_classes_runs_only_the_checks_that_fit_into_the_budget() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/eight", "target/audit-eight"]);
    let class = |name: &str| {
        json!({
            "class": format!("Example\\Eight\\{name}"), "file": format!("src/{name}.php"), "findings": [],
            "outcomes": [
                holds("StandardCanFinish"),
                holds("StandardFinishes"),
                holds("StandardNoOpenOperationAtTheEnd"),
                holds("StandardNoPhpError"),
                holds("StandardHandlersFinishAtTheEnd")
            ],
            "maxOperations": 8, "batchSize": 2, "world": empty_world(), "uncovered": []
        })
    };
    let names = ["Eight", "Five", "Four", "One", "Seven", "Six", "Three", "Two"];
    let expected = json!({
        "classes": names.map(class),
        "summary": {"classes": 8, "checked": 8, "refused": 0, "findings": 0, "violated": 0, "undetermined": 0}
    });

    assert_eq!((status, report), (Some(0), expected));
}

fn world_outcomes(class: &str) -> Value {
    let output = format!("target/audit-world/{class}");
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/world", &output]);
    let classes = report["classes"].as_array().unwrap();
    classes.iter().find(|report| report["class"] == format!("Example\\World\\{class}")).unwrap()["outcomes"].clone()
}

#[test]
fn workflow_that_ends_only_on_a_signal_gets_the_signal_in_the_audit() {
    let expected = json!([
        holds("StandardCanFinish"),
        holds("StandardFinishes"),
        holds("StandardNoOpenOperationAtTheEnd"),
        holds("StandardNoPhpError"),
        holds("StandardHandlersFinishAtTheEnd"),
        holds("StandardAwaitsAreYielded")
    ]);

    assert_eq!(world_outcomes("Waiting"), expected);
}

#[test]
fn saga_compensates_after_an_activity_failure_in_the_audit() {
    let expected = json!([
        holds("StandardCanFinish"),
        holds("StandardFinishes"),
        holds("StandardNoOpenOperationAtTheEnd"),
        holds("StandardNoPhpError"),
        holds("StandardHandlersFinishAtTheEnd"),
        holds("StandardStarts_book"),
        holds("StandardStarts_cancel")
    ]);

    assert_eq!(world_outcomes("Saga"), expected);
}

#[test]
fn update_that_starts_an_activity_arrives_in_the_audit() {
    let expected = json!([
        holds("StandardCanFinish"),
        holds("StandardFinishes"),
        holds("StandardNoOpenOperationAtTheEnd"),
        holds("StandardNoPhpError"),
        holds("StandardHandlersFinishAtTheEnd"),
        holds("StandardStarts_approve"),
        holds("StandardAwaitsAreYielded")
    ]);

    assert_eq!(world_outcomes("Approval"), expected);
}

#[test]
fn missing_project() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "tests/php/audit/missing", "target/audit-missing"]).output().unwrap();
    assert_eq!((output.status.code(), output.stdout), (Some(2), Vec::new()));
}

fn audit_of(class: &str) -> Command {
    let project = std::path::Path::new("target/audit-exit").join(std::thread::current().name().unwrap().replace("::", "/"));
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::copy("tests/php/audit/composer.json", project.join("composer.json")).unwrap();
    let file = format!("src/{class}.php");
    std::fs::copy(format!("tests/php/audit/{file}"), project.join(file)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.args(["audit", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC]).arg(&project).arg(project.join("output"));
    command
}

#[test]
fn exit_code_for_clean_audit() {
    assert_eq!(audit_of("Clean").output().unwrap().status.code(), Some(0));
}

#[test]
fn exit_code_for_refused_audit() {
    let output = audit_of("Refused").output().unwrap();
    let mut report: Value = serde_json::from_slice(&output.stdout).unwrap();
    report["classes"][0].as_object_mut().unwrap().remove("seconds");
    report["summary"].as_object_mut().unwrap().remove("seconds");
    let expected = json!({
        "classes": [{
            "class": "Example\\Refused", "file": "src/Refused.php", "findings": [], "outcomes": [],
            "error": "Unsupported variable argument of the built-in function similar_text(), which the model does not know in Refused.php:18."
        }],
        "summary": {"classes": 1, "checked": 0, "refused": 1, "findings": 0, "violated": 0, "undetermined": 0}
    });
    let message = "The audit checked no class, because the tool refused each workflow class. Read the error of each class in the report.\n";
    assert_eq!((output.status.code(), report, String::from_utf8(output.stderr).unwrap()), (Some(2), expected, message.to_string()));
}

#[test]
fn audit_of_a_project_without_a_workflow_class() {
    let project = Path::new("target/audit-exit/without-workflow");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::copy("tests/php/audit/composer.json", project.join("composer.json")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(project).arg(project.join("output")).output().unwrap();
    let message = "The project has no concrete workflow class. The tool searches the autoload paths of composer.json and the other folders of the project. It does not search vendor, test and stub folders and folders with a composer.json of their own. Give the project directory of a class with the attribute #[WorkflowInterface], or add its file to autoload in composer.json.\n";
    assert_eq!((output.status.code(), output.stdout, String::from_utf8(output.stderr).unwrap()), (Some(2), Vec::new(), message.to_string()));
}

#[test]
fn exit_code_for_undetermined_audit() {
    let bin = std::env::current_dir().unwrap().join("target/audit-exit/bin");
    fake_checker(&bin, "#!/bin/sh\necho '{\"status\":\"memory-limit\"}'\n");
    let output = audit_of("Clean").env("PATH", bin).output().unwrap();
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn class_that_does_not_finish_goes_back_to_one_event_in_a_batch() {
    let expected = r#"Example\Pair\Pair   src/Pair.php
  World: start(1) or start(0); left returns null or fails; right returns null or fails
  Not covered: other int values, a cancellation request for the checks other than StandardFinishesAfterCancel, StandardCleanupRunsAfterCancel and StandardStarts_<name>, a failure of an operation in a run with a cancellation request
  violated      StandardNoPhpError: PHP raises an error in the workflow code.
      In the last state of the trace: status = stuck, PHP error = DivisionByZeroError: Division by zero at src/Pair.php:37
      1. start(1)
         -> ExecuteActivity left() at src/Pair.php:24
         -> ExecuteActivity right() at src/Pair.php:31
      2. the result null of left, the result null of right
         -> Panic: Division by zero
  8 checks hold with one event in a batch

1 classes: 1 checked, 0 refused, 0 findings, 1 violated, 0 undetermined
"#;

    assert_eq!(limited_pair("audit-pair", "BatchSize == 2"), expected);
}

#[test]
fn violation_of_two_events_stays_in_the_smaller_world() {
    let expected = r#"Example\Pair\Pair   src/Pair.php
  World: start(1); left returns null or fails; right returns null or fails
  Not covered: each array with an element, enum case and int value that the tool dropped at the limit, other int values, a cancellation request
  undetermined  StandardFinishes: The check stopped at the memory limit of 1024 MB. Give the option maxOperations or a smaller world. The class handles a cancellation. Run check with the option cancellable.
  violated      StandardNoPhpError: PHP raises an error in the workflow code.
      In the last state of the trace: status = stuck, PHP error = DivisionByZeroError: Division by zero at src/Pair.php:37
      1. start(1)
         -> ExecuteActivity left() at src/Pair.php:24
         -> ExecuteActivity right() at src/Pair.php:31
      2. the result null of left, the result null of right
         -> Panic: Division by zero
  6 checks hold with one event in a batch

1 classes: 1 checked, 0 refused, 0 findings, 1 violated, 1 undetermined
"#;

    assert_eq!(limited_pair("audit-small-pair", "BatchSize"), expected);
}

fn limited_pair(output: &str, model: &str) -> String {
    let directory = std::env::current_dir().unwrap().join("target").join(output);
    let bin = directory.join("bin");
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let limit = format!("case \"$5\" in StandardFinishes.cfg|Pair_Ends.cfg) if grep -q '{model}' Pair.tla; then {OUT_OF_MEMORY}; fi;; esac");
    fake_checker(&bin, &format!("#!/bin/sh\n{limit}\nexec '{}' \"$@\"\n", everystate.display()));

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--text", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/pair"])
        .arg(directory.join("output"))
        .env("PATH", format!("{}:{path}", bin.display()))
        .output()
        .unwrap();

    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn checker_that_sleeps_stops_at_the_wall_time_limit() {
    let bin = std::env::current_dir().unwrap().join("target/audit-loop/bin");
    fake_checker(&bin, "#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\nexec sleep 3600\n");
    let mut audit = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--seconds", "1", "tests/php/audit/loop", "target/audit-loop/output"])
        .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let status = wait_until(|| audit.try_wait().unwrap());
    let mut stdout = vec![];
    audit.stdout.take().unwrap().read_to_end(&mut stdout).unwrap();

    assert_eq!((status.code(), report(&stdout)), (Some(3), forever(NO_PROGRESS, 2)));
}

#[test]
fn checker_that_does_not_give_its_version_stops_at_the_wall_time_limit() {
    let bin = std::env::current_dir().unwrap().join("target/audit-version/bin");
    fake_checker(&bin, "#!/bin/sh\nif [ \"$1\" = -version ]; then exec sleep 3600; fi\nexit 1\n");
    let mut audit = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--seconds", "1", "tests/php/audit/loop", "target/audit-version/output"])
        .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let status = wait_until(|| audit.try_wait().unwrap());
    let mut stdout = vec![];
    audit.stdout.take().unwrap().read_to_end(&mut stdout).unwrap();

    assert_eq!((status.code(), report(&stdout)), (Some(3), forever(NO_PROGRESS, 2)));
}

#[test]
fn slow_computer_gives_the_verdicts_of_a_fast_computer() {
    let directory = twa::temp_directory("slow").unwrap();
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let script = format!("#!/bin/sh\nif [ \"$1\" = -json ]; then sleep 1; fi\nexec '{}' \"$@\"\n", everystate.display());
    fake_checker(&directory.join("bin"), &script);

    let fast = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit", "target/audit-fast"]);
    let slow = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--seconds", "2", "tests/php/audit"])
        .arg(directory.join("output"))
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!((slow.status.code(), report(&slow.stdout)), fast);
}

#[test]
fn budget_under_the_tool_and_the_reserve_starts_no_checker() {
    let (status, report) = audit(&["--seconds", "60", "--memory", "8", "tests/php/audit/loop", "target/audit-memory"]);
    assert_eq!((status, report), (Some(3), forever(NO_CHECKER, 1)));
}

#[test]
fn larger_bound_finds_a_violation_after_eight_operations() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/deep", "target/audit-deep"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Deep\\Deep", "file": "src/Deep.php",
                "findings": [
                    {"class": "Example\\Deep\\Deep", "construct": "Temporal\\Workflow::executeActivity()", "reason": "dropped promise", "message": "The workflow does not wait for it, so its error is lost and it can stop when the workflow ends. Use yield.", "possible": false, "file": "src/Deep.php", "line": 22, "column": 9, "start": 504, "end": 526, "chain": ["Example\\Deep\\Deep::run"]},
                    {"class": "Example\\Deep\\Deep", "construct": "Temporal\\Workflow::executeActivity()", "reason": "dropped promise", "message": "The workflow does not wait for it, so its error is lost and it can stop when the workflow ends. Use yield.", "possible": false, "file": "src/Deep.php", "line": 23, "column": 9, "start": 536, "end": 560, "chain": ["Example\\Deep\\Deep::run"]}
                ],
                "outcomes": [
                    holds("StandardCanFinish"),
                    holds("StandardFinishes"),
                    {
                        "rule": "StandardNoOpenOperationAtTheEnd", "check": "StandardNoOpenOperationAtTheEnd",
                        "passed": false, "verdict": "violated", "message": "A run finishes with an open operation.",
                        "values": ["finished = true", "open operation = true"]
                    },
                    holds("StandardNoPhpError"),
                    holds("StandardHandlersFinishAtTheEnd"),
                    holds("StandardStarts_step"),
                    holds("StandardStarts_late"),
                    holds("StandardStarts_later")
                ],
                "maxOperations": null, "batchSize": 2, "world": {"arguments": [], "results": {"step": [null], "late": [null], "later": [null]}, "failures": {"step": [{}], "late": [{}], "later": [{}]}, "signals": {}, "updates": {}}, "uncovered": []
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 2, "violated": 1, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(1), expected));
}

#[test]
fn larger_bound_finds_a_php_error_after_eight_operations() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/late", "target/audit-late"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Late\\Late", "file": "src/Late.php", "findings": [],
                "outcomes": [
                    holds("StandardCanFinish"),
                    {
                        "rule": "StandardFinishes", "check": "StandardFinishes", "passed": false, "verdict": "violated",
                        "message": "A run of the workflow does not finish when each signal and update of the world arrives.",
                        "loop": 10
                    },
                    holds("StandardNoOpenOperationAtTheEnd"),
                    {
                        "rule": "StandardNoPhpError", "check": "StandardNoPhpError", "passed": false, "verdict": "violated",
                        "message": "PHP raises an error in the workflow code.",
                        "values": ["status = stuck", "PHP error = UnhandledMatchError: Unhandled match case 10 at src/Late.php:27"]
                    },
                    holds("StandardHandlersFinishAtTheEnd"),
                    holds("StandardStarts_flag"),
                    holds("StandardStarts_charge")
                ],
                "maxOperations": null, "batchSize": 2, "world": {"arguments": [], "results": {"flag": [true, false], "charge": [null]}, "failures": {"flag": [{}], "charge": [{}]}, "signals": {}, "updates": {}}, "uncovered": []
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 0, "violated": 2, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(1), expected));
}

#[test]
fn class_that_never_ends_names_its_cycle_and_the_way_out() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/endless", "target/audit-endless"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Endless\\Endless", "file": "src/Endless.php", "findings": [],
                "outcomes": [
                    {
                        "rule": "StandardCanFinish", "check": "StandardCanFinish", "passed": false, "verdict": "violated",
                        "message": "No run of the workflow finishes. The run repeats timer in Endless.php:18 for ever. Only a cancellation ends it.",
                        "unreached": "finished"
                    },
                    {
                        "rule": "StandardFinishes", "check": "StandardFinishes", "passed": false, "verdict": "violated",
                        "message": "A run of the workflow does not finish when each signal and update of the world arrives. The run repeats timer in Endless.php:18 for ever. Only a cancellation ends it.",
                        "loop": 1
                    },
                    holds("StandardNoOpenOperationAtTheEnd"),
                    holds("StandardNoPhpError"),
                    holds("StandardHandlersFinishAtTheEnd")
                ],
                "maxOperations": null, "batchSize": 2, "world": empty_world(), "uncovered": []
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 0, "violated": 2, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(1), expected));
}

fn round_class(report: &Value, class: &str) -> Value {
    report["classes"].as_array().unwrap().iter().find(|found| found["class"] == format!("Example\\Rounds\\{class}")).unwrap().clone()
}

#[test]
fn loop_that_an_operation_ends_holds_with_a_named_assumption() {
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/rounds", "target/audit-rounds-poll"]);
    let poll = round_class(&report, "Poll");
    let verdicts: Vec<&Value> = poll["outcomes"].as_array().unwrap().iter().map(|outcome| &outcome["verdict"]).collect();
    assert_eq!(verdicts, vec!["holds"; 6]);
    assert_eq!(poll["outcomes"][1]["assumptions"], json!(["Each loop of the workflow ends, because isReady returns true at some time."]));
}

#[test]
fn loop_on_unknown_data_holds_with_the_condition_as_the_way_out() {
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/rounds", "target/audit-rounds-prices"]);
    let prices = round_class(&report, "Prices");
    let verdicts: Vec<&Value> = prices["outcomes"].as_array().unwrap().iter().map(|outcome| &outcome["verdict"]).collect();
    assert_eq!(verdicts, vec!["holds"; 6]);
    assert_eq!(prices["uncovered"], json!([]));
    assert_eq!(
        prices["outcomes"][1]["assumptions"],
        json!([
            "The tool does not know the float 1.5 in Prices.php:19. It takes the result as a value that the model does not know.",
            "Each loop of the workflow ends, because (yield $shop->execute('price')) > 1.5 is false in src/Prices.php:19 at some time."
        ])
    );
}

#[test]
fn unknown_element_in_a_closed_loop_leaves_only_the_guessed_start_possible() {
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/rounds", "target/audit-rounds-baskets"]);
    let baskets = round_class(&report, "Baskets");
    let verdicts: Vec<(&str, &str)> =
        baskets["outcomes"].as_array().unwrap().iter().map(|outcome| (outcome["check"].as_str().unwrap(), outcome["verdict"].as_str().unwrap())).collect();
    assert_eq!(baskets["maxOperations"], Value::Null);
    assert_eq!(
        verdicts,
        [
            ("StandardCanFinish", "holds"),
            ("StandardFinishes", "holds"),
            ("StandardNoOpenOperationAtTheEnd", "holds"),
            ("StandardNoPhpError", "holds"),
            ("StandardHandlersFinishAtTheEnd", "holds"),
            ("StandardStarts_count", "holds"),
            ("StandardStarts_basket", "holds"),
            ("StandardStarts_send", "possible")
        ]
    );
}

#[test]
fn loop_with_an_await_timeout_closes() {
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/rounds", "target/audit-rounds-reviews"]);
    let reviews = round_class(&report, "Reviews");
    let verdicts: Vec<&Value> = reviews["outcomes"].as_array().unwrap().iter().map(|outcome| &outcome["verdict"]).collect();
    assert_eq!(verdicts, vec!["holds"; 7]);
}

#[test]
fn counter_that_grows_in_a_loop_is_named() {
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/rounds", "target/audit-rounds-pages"]);
    let pages = round_class(&report, "Pages");
    assert_eq!(pages["maxOperations"], 512);
    assert_eq!(
        pages["outcomes"][1]["message"],
        "The check StandardFinishes found no violation before the bound maxOperations = 512 stopped a run. The variable $page changes in each round of a loop, so the number of states has no limit."
    );
}

#[test]
fn type_alternatives_reach_each_branch_of_an_int_result() {
    let with = verdicts("Example\\Types\\Counted", json!({"standard": true, "alternatives": "types"}));
    let without = verdicts("Example\\Types\\Counted", json!({"standard": true}));
    let holds = |name: &str| (name.to_string(), json!("holds"), Value::Null);
    let reached = [
        holds("StandardCanFinish"),
        holds("StandardFinishes"),
        holds("StandardNoOpenOperationAtTheEnd"),
        holds("StandardNoPhpError"),
        holds("StandardHandlersFinishAtTheEnd"),
        holds("StandardStarts_count"),
        holds("StandardStarts_none"),
        holds("StandardStarts_some"),
    ];
    let mut missed = reached.clone();
    missed[6] = (
        "StandardStarts_none".into(),
        json!("undetermined"),
        json!(
            "No run starts none in a world without failures. Give the option \"failures\", for example {\"failures\": {\"count\": [\"failed\"], \"some\": [\"failed\"]}}, or run `twa audit`, which gives a failure to each operation."
        ),
    );
    assert_eq!((with, without), (reached.to_vec(), missed.to_vec()));
}

#[test]
fn type_alternatives_reach_each_match_arm_of_an_enum_result() {
    let arm = |value: &str| json!({"reachable": {"equals": [{"property": ["arm"]}, {"value": value}]}});
    let options = json!({"alternatives": "types", "rules": {"Low": arm("low"), "Middle": arm("middle"), "High": arm("high")}});
    let holds = |name: &str| (name.to_string(), json!("holds"), Value::Null);
    assert_eq!(verdicts("Example\\Types\\Graded", options), [holds("Low"), holds("Middle"), holds("High")]);
}

#[test]
fn item_of_an_array_with_no_known_element_type_stays_in_the_model() {
    let (_, report) = audit(&["tests/php/audit/types", "target/audit-types-items"]);
    let paid = |class: &str| {
        let found = report["classes"].as_array().unwrap().iter().find(|found| found["class"] == format!("Example\\Types\\{class}")).unwrap();
        found["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardStarts_paid").unwrap()["verdict"].clone()
    };

    assert_eq!((paid("Searched"), paid("Remembered"), paid("Given")), (json!("possible"), json!("possible"), json!("holds")));
}

#[test]
fn result_that_makes_an_enum_has_the_values_of_its_cases() {
    let found = |class: &str| {
        let verdicts = verdicts(class, json!({"standard": true, "alternatives": "types"}));
        ["StandardNoPhpError", "StandardStarts_paid", "StandardStarts_alarm"].map(|name| verdicts.iter().find(|(check, _, _)| check == name).unwrap().1.clone())
    };

    assert_eq!(
        (found("Example\\Types\\Answered"), found("Example\\Types\\Tried")),
        ([json!("holds"), json!("holds"), json!("holds")], [json!("holds"), json!("holds"), json!("holds")])
    );
}

#[test]
fn type_alternatives_of_a_name_are_the_union_of_its_call_types() {
    let started = |name: &str| json!({"reachable": {"started": name}});
    let options = json!({"alternatives": "types", "rules": {"FalseForTrue": started("falseForTrue"), "TrueForFalse": started("trueForFalse")}});
    let holds = |name: &str| (name.to_string(), json!("holds"), Value::Null);
    assert_eq!(verdicts("Example\\Types\\Picked", options), [holds("FalseForTrue"), holds("TrueForFalse")]);
}

#[test]
fn type_alternatives_of_int_and_bool_calls_are_refused() {
    let project = Project::open(Path::new("tests/php/audit/types")).unwrap();
    let options: ModelOptions = serde_json::from_value(json!({"alternatives": "types"})).unwrap();
    let error = twa::check(&project, "Example\\Types\\Mixed", &options, Path::new("target/audit-types/mixed")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "The calls of pick ask different result types. Set the results of pick. Give the option \"results\": {\"pick\": [<result>]}."
    );
}

#[test]
fn type_alternatives_of_a_literal_true_result_are_only_true() {
    let options = json!({"alternatives": "types", "rules": {"AnswerFalse": {"reachable": {"equals": [{"property": ["answer"]}, {"value": false}]}}}});
    assert_eq!(
        verdicts("Example\\Types\\Sure", options),
        [("AnswerFalse".to_string(), json!("violated"), json!("The state of the rule AnswerFalse is not reachable."))]
    );
}

#[test]
fn class_with_the_workflow_interface_in_another_file() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/found", "target/audit-found"]);
    let assumption = "The tool does not know the result of time() in Clock.php:11. It takes the result as a value that the model does not know.";
    let assumed = |name: &str| {
        let mut outcome = holds(name);
        outcome["assumptions"] = json!([assumption]);
        outcome
    };
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Found\\Clock", "file": "src/Clock.php",
                "findings": [{"class": "Example\\Found\\Clock", "construct": "time()", "reason": "wall clock", "message": "The time is different in a replay. Use Workflow::now().", "possible": false, "file": "src/Clock.php", "line": 11, "column": 16, "start": 139, "end": 143, "chain": ["Example\\Found\\Clock::run"]}],
                "outcomes": [
                    assumed("StandardCanFinish"),
                    assumed("StandardFinishes"),
                    assumed("StandardNoOpenOperationAtTheEnd"),
                    assumed("StandardNoPhpError"),
                    assumed("StandardHandlersFinishAtTheEnd")
                ],
                "assumptions": [assumption],
                "maxOperations": 8, "batchSize": 2, "world": empty_world(), "uncovered": []
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 1, "violated": 0, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(1), expected));
}

#[test]
fn abstract_workflow_class_is_not_a_workflow() {
    let (status, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/inherited", "target/audit-inherited"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Inherited\\Concrete", "file": "src/Concrete.php", "findings": [],
                "outcomes": [
                    holds("StandardCanFinish"),
                    holds("StandardFinishes"),
                    holds("StandardNoOpenOperationAtTheEnd"),
                    holds("StandardNoPhpError"),
                    holds("StandardHandlersFinishAtTheEnd")
                ],
                "maxOperations": 8, "batchSize": 2, "world": empty_world(), "uncovered": []
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 0, "violated": 0, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(0), expected));
}

fn open_operation_at_the_memory_limit(class: &str, output: &str) -> Value {
    let directory = std::env::current_dir().unwrap().join("target").join(output);
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let script = format!("#!/bin/sh\nif [ \"$1\" = -json ] && [ \"$7\" != -simulate ]; then {OUT_OF_MEMORY}; fi\nexec '{}' \"$@\"\n", everystate.display());
    fake_checker(&directory.join("bin"), &script);
    let options = directory.join("options.json");
    std::fs::write(&options, json!({"standard": true, "alternatives": "types"}).to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["check", "tests/php/audit/sampled", class])
        .arg(directory.join("model"))
        .arg(&options)
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap();

    let outcomes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    outcomes.into_iter().find(|outcome| outcome["check"] == "StandardNoOpenOperationAtTheEnd").unwrap()
}

#[test]
fn sampled_run_finds_an_open_activity_after_the_memory_limit() {
    let first = open_operation_at_the_memory_limit("Example\\Sampled\\Rounds", "audit-sampled-first");
    let second = open_operation_at_the_memory_limit("Example\\Sampled\\Rounds", "audit-sampled-second");
    assert_eq!(
        (&first["verdict"], &first["message"], first["trace"].as_array().unwrap().len(), &second["trace"]),
        (&json!("violated"), &json!("A run finishes with an open operation."), 25, &first["trace"])
    );
}

#[test]
fn sampled_runs_without_a_violation_stay_undetermined() {
    let outcome = open_operation_at_the_memory_limit("Example\\Sampled\\QuietRounds", "audit-sampled-quiet");
    assert_eq!(
        (&outcome["verdict"], &outcome["message"]),
        (&json!("undetermined"), &json!(format!("The check stopped at the memory limit of 1024 MB.{SAMPLED}{ADVICE}")))
    );
}

#[test]
fn operation_start_after_the_bound_is_undetermined() {
    let outcomes = checked("deep", "Example\\Deep\\Deep", json!({"standard": true, "maxOperations": 8}), "audit-deep-bound");
    let verdicts: Vec<_> = outcomes.iter().map(|outcome| (outcome.check.as_str(), json!(outcome.verdict), outcome.message.as_deref())).collect();
    assert_eq!(
        verdicts,
        [
            (
                "StandardCanFinish",
                json!("undetermined"),
                Some("No run of the workflow finishes before the bound maxOperations = 8 stopped a run. Give a larger maxOperations.")
            ),
            (
                "StandardFinishes",
                json!("undetermined"),
                Some("The check StandardFinishes found no violation before the bound maxOperations = 8 stopped a run. Give a larger maxOperations.")
            ),
            (
                "StandardNoOpenOperationAtTheEnd",
                json!("undetermined"),
                Some(
                    "The check StandardNoOpenOperationAtTheEnd found no violation before the bound maxOperations = 8 stopped a run. Give a larger maxOperations."
                )
            ),
            (
                "StandardNoPhpError",
                json!("undetermined"),
                Some("The check StandardNoPhpError found no violation before the bound maxOperations = 8 stopped a run. Give a larger maxOperations.")
            ),
            (
                "StandardHandlersFinishAtTheEnd",
                json!("undetermined"),
                Some(
                    "The check StandardHandlersFinishAtTheEnd found no violation before the bound maxOperations = 8 stopped a run. Give a larger maxOperations."
                )
            ),
            ("StandardStarts_step", json!("holds"), None),
            (
                "StandardStarts_late",
                json!("undetermined"),
                Some("No run starts late before the bound maxOperations = 8 stopped a run. Give a larger maxOperations.")
            ),
            (
                "StandardStarts_later",
                json!("undetermined"),
                Some("No run starts later before the bound maxOperations = 8 stopped a run. Give a larger maxOperations.")
            ),
        ]
    );
}

#[test]
fn cyclic_hierarchy_refuses_only_its_classes() {
    let (status, report) = audit(&["tests/php/audit/cycle", "target/audit-cycle"]);
    let refused = |class: &str, cycle: &str| {
        json!({
            "class": format!("Example\\Cycle\\{class}"), "file": format!("src/{class}.php"), "findings": [], "outcomes": [],
            "error": format!("The class Example\\Cycle\\{cycle} extends itself. Remove the cycle from the parents of the class.")
        })
    };
    let expected = json!({
        "classes": [
            refused("Catching", "Broken"),
            {
                "class": "Example\\Cycle\\Clean", "file": "src/Clean.php", "findings": [],
                "outcomes": [
                    holds("StandardCanFinish"),
                    holds("StandardFinishes"),
                    holds("StandardNoOpenOperationAtTheEnd"),
                    holds("StandardNoPhpError"),
                    holds("StandardHandlersFinishAtTheEnd")
                ],
                "maxOperations": 8, "batchSize": 2, "world": empty_world(), "uncovered": []
            },
            refused("First", "First"),
            refused("Itself", "Itself"),
            refused("Mixed", "Up"),
            refused("Ping", "Ping"),
            refused("Pong", "Pong"),
            refused("Signed", "Left")
        ],
        "summary": {"classes": 8, "checked": 1, "refused": 7, "findings": 0, "violated": 0, "undetermined": 0}
    });

    assert_eq!((status, report), (Some(0), expected));
}

#[test]
fn cyclic_hierarchy_stops_check_and_lint() {
    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).output().unwrap();
        (output.status.code(), String::from_utf8(output.stderr).unwrap())
    };
    let refusal = (Some(2), "The class Example\\Cycle\\Itself extends itself. Remove the cycle from the parents of the class.\n".to_string());

    let not_linted =
        (Some(2), "src/Itself.php:11: The class Example\\Cycle\\Itself is not checked: Example\\Cycle\\Itself is a parent of itself.\n".to_string());

    assert_eq!(
        [
            run(&["check", "tests/php/audit/cycle", "Example\\Cycle\\Itself", "target/audit-cycle-check"]),
            run(&["lint", "tests/php/audit/cycle", "Example\\Cycle\\Itself"])
        ],
        [refusal, not_linted]
    );
}

#[test]
fn constant_cycle_refuses_its_class() {
    let (status, report) = audit(&["tests/php/audit/constants", "target/audit-constants"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Constants\\ClassCycle", "file": "src/ClassCycle.php", "findings": [], "outcomes": [],
                "error": "The constant Example\\Constants\\ClassCycle::A refers to itself in ClassCycle.php:14."
            },
            {
                "class": "Example\\Constants\\GlobalCycle", "file": "src/GlobalCycle.php", "findings": [], "outcomes": [],
                "error": "Unsupported constant that refers to itself in GlobalCycle.php:19."
            }
        ],
        "summary": {"classes": 2, "checked": 0, "refused": 2, "findings": 0, "violated": 0, "undetermined": 0}
    });

    assert_eq!((status, report), (Some(2), expected));
}

fn start_order(name: &str, padding: &[(&str, usize)], times: Option<Value>) -> (Vec<String>, Value) {
    let directory = twa::temp_directory(name).unwrap();
    std::fs::create_dir_all(directory.join("project/src")).unwrap();
    std::fs::copy("tests/php/audit/eight/composer.json", directory.join("project/composer.json")).unwrap();
    for class in ["One", "Two", "Three"] {
        let source = std::fs::read_to_string(format!("tests/php/audit/eight/src/{class}.php")).unwrap();
        let extra = padding.iter().find(|(name, _)| *name == class).map_or(0, |(_, size)| *size);
        std::fs::write(directory.join(format!("project/src/{class}.php")), source + &"\n".repeat(extra)).unwrap();
    }
    if let Some(times) = times {
        std::fs::create_dir_all(directory.join("output/cache")).unwrap();
        std::fs::write(directory.join("output/cache/audit-milliseconds.json"), times.to_string()).unwrap();
    }
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let starts = directory.join("starts");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = -version ]; then echo everystate; exit 0; fi\nfor last; do :; done\necho \"$last\" >> '{}'\nexec '{}' \"$@\"\n",
        starts.display(),
        everystate.display()
    );
    fake_checker(&directory.join("bin"), &script);

    Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--memory", "200"])
        .arg(directory.join("project"))
        .arg(directory.join("output"))
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap();
    let mut order: Vec<String> = vec![];
    for module in std::fs::read_to_string(&starts).unwrap().lines() {
        let class = module.trim_end_matches(".tla").trim_end_matches("_Cover").trim_end_matches("_Ends").to_string();
        if !order.contains(&class) {
            order.push(class);
        }
    }
    let kept = serde_json::from_slice(&std::fs::read(directory.join("output/cache/audit-milliseconds.json")).unwrap()).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    (order, kept)
}

#[test]
fn audit_starts_the_largest_class_file_first_when_no_time_is_kept() {
    let (order, _) = start_order("sizes", &[("One", 200), ("Two", 400)], None);

    assert_eq!(order, ["Two", "One", "Three"]);
}

#[test]
fn audit_starts_the_slowest_class_of_the_last_run_first() {
    let times = json!({"Example\\Eight\\One": 500, "Example\\Eight\\Two": 900, "Example\\Eight\\Three": 100});
    let (order, _) = start_order("times", &[], Some(times));

    assert_eq!(order, ["Two", "One", "Three"]);
}

#[test]
fn audit_keeps_the_time_of_each_class() {
    let (_, kept) = start_order("kept", &[], None);
    let mut classes: Vec<&String> = kept.as_object().unwrap().keys().collect();
    classes.sort();

    assert_eq!(classes, ["Example\\Eight\\One", "Example\\Eight\\Three", "Example\\Eight\\Two"]);
}

const ALLOCATE_300_MB: &str = "perl -e '$x = \"a\" x (300 * 1048576); sleep 2; print \"{\\\"status\\\":\\\"ok\\\"}\"'";

fn checked_through(name: &str, script: &str, project: &str, class: &str, options: Value) -> Vec<Value> {
    use std::os::unix::fs::PermissionsExt;

    let directory = std::env::current_dir().unwrap().join("target").join(name);
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let checker = directory.join("bin/everystate");
    std::fs::write(&checker, format!("#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\n{script}\nexec '{}' \"$@\"\n", everystate.display())).unwrap();
    std::fs::set_permissions(&checker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let file = directory.join("options.json");
    std::fs::write(&file, options.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["check", project, class])
        .arg(directory.join("model"))
        .arg(&file)
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap();
    let outcomes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();

    outcomes.iter().map(|outcome| json!([outcome["check"], outcome["verdict"], outcome["message"]])).collect()
}

#[test]
fn sampled_trace_confirmation_over_the_budget_stops_at_the_memory_limit() {
    let script = format!("if [ \"$1\" = conform ]; then exec {ALLOCATE_300_MB}; fi\nif [ \"$7\" != -simulate ]; then {OUT_OF_MEMORY}; fi");
    let options = json!({"standard": true, "alternatives": "types", "memory": 256});
    let outcomes = checked_through("audit-confirmation-memory", &script, "tests/php/audit/sampled", "Example\\Sampled\\Rounds", options);
    let stopped = "The check stopped at the memory limit of 256 MB. Give the option maxOperations or a smaller world.";
    let sampled = format!("The check stopped at the memory limit of 256 MB.{SAMPLED}{ADVICE}");

    assert_eq!(
        outcomes,
        vec![
            json!(["StandardCanFinish", "undetermined", stopped]),
            json!(["StandardFinishes", "undetermined", stopped]),
            json!(["StandardNoOpenOperationAtTheEnd", "undetermined", stopped]),
            json!(["StandardNoPhpError", "undetermined", sampled]),
            json!(["StandardHandlersFinishAtTheEnd", "undetermined", sampled]),
            json!(["StandardStarts_pick", "undetermined", stopped])
        ]
    );
}

#[test]
fn checker_over_the_budget_after_its_heap_stops_at_the_memory_limit() {
    let script = format!("exec {ALLOCATE_300_MB}");
    let outcomes = checked_through("audit-checker-memory", &script, "tests/php/audit", "Example\\Clean", json!({"standard": true, "memory": 256}));
    let stopped = "The check stopped at the memory limit of 256 MB. Give the option maxOperations or a smaller world.";

    assert_eq!(
        outcomes,
        vec![
            json!(["StandardCanFinish", "undetermined", stopped]),
            json!(["StandardFinishes", "undetermined", stopped]),
            json!(["StandardNoOpenOperationAtTheEnd", "undetermined", stopped]),
            json!(["StandardNoPhpError", "undetermined", stopped]),
            json!(["StandardHandlersFinishAtTheEnd", "undetermined", stopped])
        ]
    );
}

#[test]
fn tool_holds_no_sampled_trace_while_the_replay_runs() {
    let directory = std::env::current_dir().unwrap().join("target/audit-replay-memory");
    std::fs::create_dir_all(&directory).unwrap();
    let state = format!("\"{}\"", "a".repeat(100_000));
    let steps: Vec<String> = (0..400).map(|_| format!("{{\"action\":\"Next\",\"state\":{{\"batch\":\"<<>>\",\"state\":{state}}}}}")).collect();
    let report = directory.join("report.json");
    std::fs::write(&report, format!("{{\"status\":\"invariant\",\"name\":\"Sampled\",\"traces\":10,\"trace\":[{}]}}", steps.join(","))).unwrap();
    let log = directory.join("tool.log");
    std::fs::write(&log, "").unwrap();
    let script = format!(
        "if [ \"$1\" = conform ]; then ps -o rss= -p $PPID >> '{}'; exit 0; fi\nif [ \"$7\" = -simulate ]; then cat '{}'; exit 12; fi\n{OUT_OF_MEMORY}",
        log.display(),
        report.display()
    );
    checked_through("audit-replay-memory", &script, "tests/php/audit", "Example\\Clean", json!({"standard": true}));
    let kilobytes: Vec<u64> = std::fs::read_to_string(&log).unwrap().split_whitespace().map(|value| value.parse().unwrap()).collect();

    assert_eq!((kilobytes.len(), kilobytes.iter().all(|kilobytes| *kilobytes < 64 * 1024)), (20, true));
}

#[test]
fn audit_world_changes_one_signal_parameter_at_a_time() {
    let (_, report) = audit(&["tests/php/audit/signals", "target/audit-signals"]);
    let module = std::fs::read_to_string("target/audit-signals/Example/Signals/Levels/Levels.tla").unwrap();
    let signals = module.lines().find(|line| line.starts_with("Signals == ")).unwrap();

    assert_eq!(
        (signals.matches("\"pick\" :>").count(), &report["classes"][0]["hint"]),
        (7, &json!("The world changes one parameter of a message at a time. Run check with the option signals or updates for all combinations."))
    );
}

#[test]
fn run_that_finishes_before_the_time_limit_holds() {
    let directory = std::env::current_dir().unwrap().join("target/audit-finish-before-the-limit");
    std::fs::create_dir_all(&directory).unwrap();
    let digits = ["Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];
    let picked: Vec<Value> = digits.iter().enumerate().map(|(value, name)| json!({ "name": name, "value": value })).collect();
    let options = json!({ "standard": true, "seconds": 1, "maxOperations": 64, "failures": { "pick": ["none"] }, "results": { "pick": picked } });
    std::fs::write(directory.join("options.json"), options.to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["check", "tests/php/audit/loop", "Example\\Loop\\Forever"])
        .arg(directory.join("model"))
        .arg(directory.join("options.json"))
        .output()
        .unwrap();
    let outcomes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    let verdicts: Vec<_> = outcomes.iter().map(|outcome| (outcome["check"].as_str().unwrap(), outcome["verdict"].as_str().unwrap())).collect();

    assert_eq!(verdicts[..2], [("StandardCanFinish", "holds"), ("StandardFinishes", "undetermined")]);
}

#[test]
fn conversion_after_the_time_limit_starts_no_checker() {
    use std::os::unix::fs::PermissionsExt;

    let directory = std::env::current_dir().unwrap().join("target/audit-conversion-time");
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let starts = directory.join("starts.log");
    std::fs::write(&starts, "").unwrap();
    let checker = directory.join("bin/everystate");
    std::fs::write(&checker, format!("#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\necho started >> '{}'\nexit 1\n", starts.display())).unwrap();
    std::fs::set_permissions(&checker, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(directory.join("options.json"), json!({"standard": true, "seconds": 0, "signals": {"pick": [["Low", "Low", "Low"]]}}).to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg("tests/php/audit/signals")
        .arg("Example\\Signals\\Levels")
        .arg(directory.join("model"))
        .arg(directory.join("options.json"))
        .env("PATH", format!("{}:{}", directory.join("bin").display(), std::env::var("PATH").unwrap()))
        .output()
        .unwrap();
    let outcomes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    let message = "The check stopped at the time limit of 0 seconds. Give the option maxOperations or a smaller world.";

    assert_eq!(
        (
            outcomes
                .iter()
                .map(|outcome| (outcome["check"].as_str().unwrap(), outcome["verdict"].as_str().unwrap(), outcome["message"].as_str().unwrap()))
                .collect::<Vec<_>>(),
            std::fs::read_to_string(&starts).unwrap()
        ),
        (
            vec![
                ("StandardCanFinish", "undetermined", message),
                ("StandardFinishes", "undetermined", message),
                ("StandardNoOpenOperationAtTheEnd", "undetermined", message),
                ("StandardNoPhpError", "undetermined", message),
                ("StandardHandlersFinishAtTheEnd", "undetermined", message),
                ("StandardAwaitsAreYielded", "undetermined", message),
            ],
            String::new()
        )
    );
}

#[test]
fn second_world_of_the_audit_has_a_cancellation() {
    let (_, report) = audit(&["--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/cancel", "target/audit-second-world"]);
    let class = &report["classes"][0];
    let outcomes = class["outcomes"].as_array().unwrap();
    let last = &outcomes[outcomes.len() - 1];

    assert_eq!(outcomes[outcomes.len() - 2], holds("StandardFinishesAfterCancel"));
    assert_eq!(last["check"], "StandardCleanupRunsAfterCancel");
    assert_eq!(last["verdict"], "violated");
    assert_eq!(
        last["message"],
        "A cancelled scope rejects the command at src/Compensated.php:22, and the workflow ends with this error. Start the cleanup in Workflow::asyncDetached()."
    );
    assert_eq!(
        class["uncovered"],
        json!([
            "a cancellation request for the checks other than StandardFinishesAfterCancel, StandardCleanupRunsAfterCancel and StandardStarts_<name>",
            "a failure of an operation in a run with a cancellation request"
        ])
    );
}

fn limited_outcomes(directory: &str) -> Value {
    let bin = std::env::current_dir().unwrap().join(directory).join("bin");
    fake_checker(&bin, "#!/bin/sh\necho '{\"status\":\"memory-limit\"}'\n");
    let output =
        Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "tests/php/audit/cancel", &format!("{directory}/output")]).env("PATH", bin).output().unwrap();

    serde_json::from_slice::<Value>(&output.stdout).unwrap()["classes"][0]["outcomes"].take()
}

#[test]
fn cancellation_hint_follows_a_limit() {
    assert_eq!(
        limited_outcomes("target/audit-cancel-hint")[0]["message"],
        "The check stopped at the memory limit of 1024 MB. Give the option maxOperations or a smaller world. The class handles a cancellation. Run check with the option cancellable."
    );
}

#[test]
fn second_world_does_not_start_after_a_limit() {
    let outcomes = limited_outcomes("target/audit-second-world-limit");
    let checks: Vec<&str> = outcomes.as_array().unwrap().iter().map(|outcome| outcome["check"].as_str().unwrap()).collect();

    assert_eq!(
        checks,
        [
            "StandardCanFinish",
            "StandardFinishes",
            "StandardNoOpenOperationAtTheEnd",
            "StandardNoPhpError",
            "StandardHandlersFinishAtTheEnd",
            "StandardStarts_compensate"
        ]
    );
}

#[test]
fn compared_constants_join_the_alternatives_of_a_result() {
    let verdicts = verdicts("Example\\Types\\Compared", json!({"standard": true, "alternatives": "types"}));
    let started = |name: &str| verdicts.iter().find(|(check, _, _)| check == &format!("StandardStarts_{name}")).unwrap().1.clone();

    assert_eq!((started("high"), started("paid")), (json!("holds"), json!("holds")));
}

#[test]
fn compared_constants_of_start_arguments_add_one_tuple_each() {
    let outcomes = checked("types", "Example\\Types\\Compared", json!({"standard": true, "alternatives": "types"}), "audit-types-start");
    let started = |name: &str| json!(outcomes.iter().find(|outcome| outcome.check == format!("StandardStarts_{name}")).unwrap().verdict);
    let module = std::fs::read_to_string("target/audit-types-start/Compared.tla").unwrap();
    let tuples = module.lines().find(|line| line.starts_with("Tuples == ")).unwrap();

    assert_eq!((started("alarm"), started("vip"), tuples), (json!("holds"), json!("holds"), "Tuples == {\"Start0\", \"Start1\", \"Start2\", \"Start3\"}"));
}

#[test]
fn compared_constant_of_a_signal_argument_joins_with_its_neighbour() {
    audit(&["tests/php/audit/signals", "target/audit-signals-limits"]);
    let module = std::fs::read_to_string("target/audit-signals-limits/Example/Signals/Limits/Limits.tla").unwrap();
    let signals = module.lines().find(|line| line.starts_with("Signals == ")).unwrap();

    assert_eq!(
        signals,
        "Signals == {[event |-> \"signal\", message |-> (\"set\" :> <<0>>)], [event |-> \"signal\", message |-> (\"set\" :> <<1>>)], [event |-> \"signal\", message |-> (\"set\" :> <<7>>)], [event |-> \"signal\", message |-> (\"set\" :> <<6>>)]}"
    );
}

#[test]
fn operation_after_a_loop_with_no_way_out_never_starts() {
    let (_, report) = audit(&["tests/php/audit/renewal", "target/audit-renewal"]);
    let close = report["classes"][0]["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardStarts_close").unwrap();

    assert_eq!(
        (&report["classes"][0]["maxOperations"], &close["verdict"], &close["message"]),
        (&Value::Null, &json!("violated"), &json!("No run starts close."))
    );
}

#[test]
fn trace_of_a_compared_start_constant_shows_the_argument_values() {
    let settings = json!({"alternatives": "types", "rules": {"NoAlarm": {"never": {"started": "alarm"}}}});
    let outcomes = checked("types", "Example\\Types\\Compared", settings.clone(), "audit-types-start-trace");
    let options: ModelOptions = serde_json::from_value(settings).unwrap();

    assert_eq!(
        (serde_json::to_value(&outcomes[0].trace).unwrap(), twa::report("Example\\Types\\Compared", &options, &outcomes)),
        (
            json!([
                {
                    "status": "running",
                    "events": [{"arguments": [42, "plan"], "event": "start"}],
                    "commands": [
                        {"args": [], "at": ["src/Compared.php:19"], "command": "ExecuteActivity", "id": 1, "name": "level", "wait": false},
                        {"command": "Ack"}
                    ]
                },
                {
                    "status": "running",
                    "events": [{"event": "reply", "id": 1, "ok": true, "value": 0}],
                    "commands": [{"args": [], "at": ["src/Compared.php:23"], "command": "ExecuteActivity", "id": 2, "name": "status", "wait": false}]
                },
                {
                    "status": "running",
                    "events": [{"event": "reply", "id": 2, "ok": true, "value": "status"}],
                    "commands": [{"args": [], "at": ["src/Compared.php:28"], "command": "ExecuteActivity", "id": 3, "name": "alarm", "wait": false}]
                }
            ]),
            "Example\\Types\\Compared\n  violated      NoAlarm: The rule NoAlarm is violated.\n      In the last state of the trace: started(alarm) = true\n      1. start(42, \"plan\")\n         -> ExecuteActivity level() at src/Compared.php:19\n      2. the result 0 of level\n         -> ExecuteActivity status() at src/Compared.php:23\n      3. the result \"status\" of status\n         -> ExecuteActivity alarm() at src/Compared.php:28\n\n1 checks: 0 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors".to_string()
        )
    );
}

fn inputs_outcomes(arguments: &[&str], class: &str) -> Value {
    let (_, report) = audit(arguments);
    let found = report["classes"].as_array().unwrap().iter().find(|report| report["class"] == class).unwrap();

    found["outcomes"].clone()
}

fn standard_holds(starts: &[&str]) -> Value {
    let checks = ["StandardCanFinish", "StandardFinishes", "StandardNoOpenOperationAtTheEnd", "StandardNoPhpError", "StandardHandlersFinishAtTheEnd"];
    let starts = starts.iter().map(|name| format!("StandardStarts_{name}"));

    json!(checks.iter().map(|check| check.to_string()).chain(starts).map(|check| holds(&check)).collect::<Vec<_>>())
}

#[test]
fn declared_array_result_gets_a_list_with_one_element() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-array"], "Example\\Inputs\\Purge");

    assert_eq!(outcomes, standard_holds(&["trashed", "purge"]));
}

#[test]
fn array_property_of_a_start_argument_gets_a_list_with_one_element() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-array-property"], "Example\\Inputs\\Labeling");

    assert_eq!(outcomes, standard_holds(&["print"]));
}

#[test]
fn array_property_of_a_start_argument_gets_the_keys_of_its_docblock() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-array-keys"], "Example\\Inputs\\Packing");

    assert_eq!(outcomes, standard_holds(&["pack"]));
}

#[test]
fn open_timer_at_the_end_does_no_harm() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-open-timer"], "Example\\Inputs\\Hotel");

    let mut expected = standard_holds(&["book"]);
    expected.as_array_mut().unwrap().extend(["StandardAwaitsAreYielded", "StandardFinishesAfterCancel"].map(holds));

    assert_eq!(outcomes, expected);
}

#[test]
fn list_with_two_elements_finds_an_activity_that_the_run_leaves_open() {
    let (_, report) = audit(&["tests/php/audit/inputs", "target/audit-inputs-two-elements"]);
    let found = report["classes"].as_array().unwrap().iter().find(|report| report["class"] == "Example\\Inputs\\Hostel").unwrap();

    assert_eq!(found["outcomes"][1]["verdict"], "holds");
    assert_eq!(found["outcomes"][2]["check"], "StandardNoOpenOperationAtTheEnd");
    assert_eq!(found["outcomes"][2]["verdict"], "violated");
    assert_eq!(found["outcomes"][2]["message"], "A run finishes with an open operation. The run needs a list with two elements or the integer 2 in an input.");
}

#[test]
fn enum_argument_gets_each_case() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-enum"], "Example\\Inputs\\Booking");

    assert_eq!(outcomes, standard_holds(&["book", "cancel"]));
}

#[test]
fn start_that_only_the_minimum_version_reaches_holds() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-version"], "Example\\Inputs\\Paced");

    assert_eq!(outcomes, standard_holds(&["pace", "tick"]));
}

#[test]
fn universal_checks_do_not_run_on_the_minimum_version_start() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-drift"], "Example\\Inputs\\Drift");

    assert_eq!(outcomes, standard_holds(&["steer", "coast"]));
}

#[test]
fn start_check_on_an_enum_with_more_than_four_cases_is_not_violated() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-cases"], "Example\\Inputs\\Leveled");
    let mut expected = standard_holds(&[]);
    expected.as_array_mut().unwrap().push(json!({
        "rule": "StandardStarts_raise", "check": "StandardStarts_raise", "passed": false, "verdict": "undetermined",
        "message": "No run starts raise in the world of the audit. The world does not hold each case of Example\\Inputs\\Level between its first and its last case.",
        "unreached": {"started": "raise"}
    }));

    assert_eq!(outcomes, expected);
}

fn small_world_report(class: &str) -> Value {
    let directory = std::env::current_dir().unwrap().join("target/audit-inputs-dropped").join(class);
    let bin = directory.join("bin");
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\nfor argument; do module=$argument; done\nif grep -q 'Start1' \"$module\"; then echo '{{\"status\": \"error\", \"message\": \"java.lang.OutOfMemoryError\"}}'; exit 255; fi\nexec '{}' \"$@\"\n",
        everystate.display()
    );
    fake_checker(&bin, &script);
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "tests/php/audit/inputs"])
        .arg(directory.join("output"))
        .env("PATH", format!("{}:{path}", bin.display()))
        .output()
        .unwrap();
    let report = report(&output.stdout);
    let classes = report["classes"].as_array().unwrap();

    classes.iter().find(|report| report["class"] == format!("Example\\Inputs\\{class}")).unwrap().clone()
}

#[test]
fn enum_result_has_the_same_cases_in_the_small_world() {
    let found = small_world_report("Rating");
    let world = json!({
        "arguments": [[]], "results": {"rate": [{"name": "One"}, {"name": "Five"}]}, "failures": {"rate": [{}]}, "signals": {}, "updates": {}
    });
    let uncovered = json!([
        "other elements of an array input",
        "each case of Example\\Inputs\\Level between its first and its last case",
        "each array with an element, enum case and int value that the tool dropped at the limit"
    ]);

    assert_eq!((&found["world"], &found["uncovered"]), (&world, &uncovered));
}

#[test]
fn added_alternatives_that_pass_the_limit_are_dropped() {
    let found = small_world_report("Booking");
    let mut expected = standard_holds(&["book"]);
    expected.as_array_mut().unwrap().push(json!({
        "rule": "StandardStarts_cancel", "check": "StandardStarts_cancel", "passed": false, "verdict": "undetermined",
        "message": "No run starts cancel in the world of the audit. The world does not hold each array with an element, enum case and int value that the tool dropped at the limit.",
        "unreached": {"started": "cancel"}
    }));

    assert_eq!(found["outcomes"], expected);
}

#[test]
fn enum_field_of_an_object_argument_gets_each_case() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-field"], "Example\\Inputs\\Trip");

    assert_eq!(outcomes, standard_holds(&["reserve", "release"]));
}

#[test]
fn bool_property_of_an_object_start_argument_gets_both_values() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-object-argument"], "Example\\Inputs\\Shipping");

    assert_eq!(outcomes, standard_holds(&["pack", "expedite"]));
}

#[test]
fn start_check_on_an_array_start_argument_with_one_value_is_not_violated() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-array-argument"], "Example\\Inputs\\Request");
    let mut expected = standard_holds(&["pack"]);
    expected.as_array_mut().unwrap().push(json!({
        "rule": "StandardStarts_expedite", "check": "StandardStarts_expedite", "passed": false, "verdict": "undetermined",
        "message": "No run starts expedite in the world of the audit. The world does not hold other elements of an array input.",
        "unreached": {"started": "expedite"}
    }));

    assert_eq!(outcomes, expected);
}

#[test]
fn start_check_on_a_variadic_start_argument_is_not_violated() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-variadic-argument"], "Example\\Inputs\\Batch");
    let mut expected = standard_holds(&["pack"]);
    expected.as_array_mut().unwrap().push(json!({
        "rule": "StandardStarts_expedite", "check": "StandardStarts_expedite", "passed": false, "verdict": "undetermined",
        "message": "No run starts expedite in the world of the audit. The world does not hold other elements of an array input.",
        "unreached": {"started": "expedite"}
    }));

    assert_eq!(outcomes, expected);
}

#[test]
fn bool_property_of_an_object_result_gets_both_values() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-object-result"], "Example\\Inputs\\Polling");

    assert_eq!(outcomes, standard_holds(&["poll", "ship"]));
}

#[test]
fn start_check_of_a_class_without_a_cut_input_stays_violated() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-dormant"], "Example\\Inputs\\Dormant");
    let mut expected = standard_holds(&["wait"]);
    expected.as_array_mut().unwrap().push(json!({
        "rule": "StandardStarts_wake", "check": "StandardStarts_wake", "passed": false, "verdict": "violated",
        "message": "No run starts wake.", "unreached": {"started": "wake"}
    }));

    assert_eq!(outcomes, expected);
}

#[test]
fn audit_finds_a_php_error_after_a_check_of_a_variadic_parameter() {
    let (status, report) = audit(&["tests/php/audit/variadic", "target/audit-variadic"]);
    let expected = json!({
        "classes": [
            {
                "class": "Example\\Variadic\\Gate", "file": "src/Gate.php", "findings": [],
                "outcomes": [
                    holds("StandardCanFinish"),
                    holds("StandardFinishes"),
                    holds("StandardNoOpenOperationAtTheEnd"),
                    {
                        "rule": "StandardNoPhpError", "check": "StandardNoPhpError", "passed": false, "verdict": "violated",
                        "message": "PHP raises an error in the workflow code.",
                        "values": ["status = failed", "PHP error = TypeError: Cannot assign string to property Example\\Variadic\\Gate::$count of type int at src/Gate.php:19"],
                    },
                    holds("StandardHandlersFinishAtTheEnd")
                ],
                "maxOperations": 8, "batchSize": 2, "world": empty_world(), "uncovered": ["other elements of an array input"]
            }
        ],
        "summary": {"classes": 1, "checked": 1, "refused": 0, "findings": 0, "violated": 1, "undetermined": 0}
    });
    assert_eq!((status, report), (Some(1), expected));
}

fn endless_loop(place: &str, start: usize, starts: &[&str]) -> Value {
    let message = format!("{STAYS_OPEN} The run repeats process in {place} for ever. Only a failure of an operation or a cancellation ends it.");
    let mut expected = vec![
        holds("StandardCanFinish"),
        json!({
            "rule": "StandardFinishes", "check": "StandardFinishes", "passed": false, "verdict": "violated", "message": message, "loop": start
        }),
    ];
    expected.extend(["StandardNoOpenOperationAtTheEnd", "StandardNoPhpError", "StandardHandlersFinishAtTheEnd"].map(holds));
    expected.extend(starts.iter().map(|name| holds(&format!("StandardStarts_{name}"))));

    json!(expected)
}

#[test]
fn int_start_argument_gets_zero() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-int-argument"], "Example\\Inputs\\Stepping");

    assert_eq!(outcomes, endless_loop("Stepping.php:19", 1, &["process"]));
}

#[test]
fn int_property_of_an_object_start_argument_gets_zero() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-int-property"], "Example\\Inputs\\Importing");

    assert_eq!(outcomes, endless_loop("Importing.php:19", 1, &["process"]));
}

#[test]
fn int_property_of_an_object_result_gets_zero() {
    let outcomes = inputs_outcomes(&["tests/php/audit/inputs", "target/audit-inputs-int-result"], "Example\\Inputs\\Paging");

    assert_eq!(outcomes, endless_loop("Paging.php:20", 2, &["page", "process"]));
}

#[test]
fn class_entry_names_the_world_and_the_inputs_that_it_does_not_hold() {
    let (_, report) = audit(&["tests/php/audit/inputs", "target/audit-inputs-world"]);
    let found = report["classes"].as_array().unwrap().iter().find(|report| report["class"] == "Example\\Inputs\\Importing").unwrap();
    let world = json!({
        "arguments": {"Start0": [{"total": 1, "size": 1}], "Start1": [{"total": 0, "size": 1}], "Start2": [{"total": 1, "size": 0}], "Start3": [{"total": 0, "size": 0}]},
        "results": {"process": [null]}, "failures": {"process": [{}]}, "signals": {}, "updates": {}
    });

    let uncovered = json!(["other values of the properties of Example\\Inputs\\Chunk", "other int values"]);

    assert_eq!((&found["world"], &found["uncovered"]), (&world, &uncovered));
}

#[test]
fn audit_text_shows_the_world_of_a_class_with_several_starts() {
    let output =
        Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", "--text", "tests/php/audit/inputs", "target/audit-inputs-world-text"]).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let block: Vec<&str> = text.lines().skip_while(|line| !line.starts_with("Example\\Inputs\\Importing ")).skip(1).take(2).collect();

    assert_eq!(
        block,
        [
            r#"  World: start({"total":1,"size":1}) or start({"total":0,"size":1}) or start({"total":1,"size":0}) or start({"total":0,"size":0}); process returns null or fails"#,
            "  Not covered: other values of the properties of Example\\Inputs\\Chunk, other int values"
        ]
    );
}

#[test]
fn array_input_is_named_once_among_the_inputs_that_the_world_does_not_hold() {
    let (_, report) = audit(&["tests/php/audit/inputs", "target/audit-inputs-array-world"]);
    let found = report["classes"].as_array().unwrap().iter().find(|report| report["class"] == "Example\\Inputs\\Purge").unwrap();

    assert_eq!(found["uncovered"], json!(["other elements of an array input"]));
}

fn messages_report(class: &str) -> Value {
    let output = std::thread::current().name().unwrap().replace("::", "/");
    let (_, report) = audit(&["tests/php/audit/messages", &format!("target/audit-messages/{output}")]);
    let classes = report["classes"].as_array().unwrap();

    classes.iter().find(|report| report["class"] == format!("Example\\Messages\\{class}")).unwrap().clone()
}

fn cannot_finish(verdict: &str, message: &str) -> Value {
    json!({"rule": "StandardCanFinish", "check": "StandardCanFinish", "passed": false, "verdict": verdict, "message": message, "unreached": "finished"})
}

fn stays_open(verdict: &str, message: &str) -> Value {
    json!({"rule": "StandardFinishes", "check": "StandardFinishes", "passed": false, "verdict": verdict, "message": message, "loop": 0})
}

fn messages_outcomes(can_finish: Value, finishes: Value, php_error: Value) -> Value {
    json!([
        can_finish,
        finishes,
        holds("StandardNoOpenOperationAtTheEnd"),
        php_error,
        holds("StandardHandlersFinishAtTheEnd"),
        holds("StandardAwaitsAreYielded")
    ])
}

#[test]
fn workflow_that_finishes_only_after_three_signals_can_finish() {
    assert_eq!(messages_report("Votes")["outcomes"], messages_outcomes(holds("StandardCanFinish"), holds("StandardFinishes"), holds("StandardNoPhpError")));
}

#[test]
fn workflow_with_a_signal_that_never_finishes_is_undetermined_at_the_last_message_budget() {
    let can_finish = cannot_finish("undetermined", "No run of the workflow finishes in the world of the audit with maxMessages = 8.");

    assert_eq!(messages_report("Stuck")["outcomes"], messages_outcomes(can_finish, open_after(1), holds("StandardNoPhpError")));
}

#[test]
fn wait_that_no_message_ends_is_violated() {
    let report = messages_report("Deaf");
    let finishes = &report["outcomes"][1];
    assert_eq!(finishes["check"], "StandardFinishes");
    assert_eq!(finishes["verdict"], "violated");
    assert_eq!(finishes["message"], STAYS_OPEN);
}

#[test]
fn workflow_without_a_handler_that_never_finishes_stays_violated() {
    let can_finish = cannot_finish("violated", "No run of the workflow finishes.");
    let finishes = stays_open("violated", STAYS_OPEN);

    assert_eq!(messages_report("Alone")["outcomes"], messages_outcomes(can_finish, finishes, holds("StandardNoPhpError")));
}

#[test]
fn signal_that_the_world_does_not_hold_makes_the_finish_checks_undetermined() {
    let can_finish = cannot_finish("undetermined", CANNOT_FINISH_WITHOUT_DELIVER);
    let finishes = stays_open("undetermined", "A run of the workflow does not finish in the world of the audit. The world does not hold the signal deliver.");

    assert_eq!(messages_report("Receiver")["outcomes"], messages_outcomes(can_finish, finishes, holds("StandardNoPhpError")));
}

#[test]
fn php_error_stays_a_violation_when_the_world_does_not_hold_a_signal() {
    let can_finish = cannot_finish("undetermined", CANNOT_FINISH_WITHOUT_DELIVER);
    let php_error = json!({
        "rule": "StandardNoPhpError", "check": "StandardNoPhpError", "passed": false, "verdict": "violated", "message": "PHP raises an error in the workflow code.",
        "values": ["status = stuck", "PHP error = Error: broken at src/Broken.php:20"]
    });

    let mut expected = messages_outcomes(can_finish, stays_open("violated", STAYS_OPEN), php_error);
    expected.as_array_mut().unwrap().pop();

    assert_eq!(messages_report("Broken")["outcomes"], expected);
}

#[test]
fn signal_with_an_unknown_argument_that_the_model_cannot_run_is_not_covered() {
    assert_eq!(messages_report("Receiver")["uncovered"], json!(["the signal deliver"]));
}

fn registered_report(class: &str) -> Value {
    let output = std::thread::current().name().unwrap().replace("::", "/");
    let (_, report) = audit(&["tests/php/audit/registered", &format!("target/audit-registered/{output}")]);
    let classes = report["classes"].as_array().unwrap();

    classes.iter().find(|report| report["class"] == format!("Example\\Registered\\{class}")).unwrap().clone()
}

#[test]
fn registered_signal_is_in_the_world() {
    let report = registered_report("Named");

    assert_eq!(
        (&report["world"]["signals"], &report["outcomes"]),
        (&json!({ "vote": [[0], [1], [7]] }), &messages_outcomes(holds("StandardCanFinish"), open_after(1), holds("StandardNoPhpError")))
    );
}

#[test]
fn dynamic_signal_gets_the_compared_names_and_another_name() {
    let report = registered_report("Dynamic");

    assert_eq!(
        (&report["world"]["signals"], &report["outcomes"]),
        (
            &json!({ "close": [[true], [false]], "other": [[true], [false]] }),
            &messages_outcomes(holds("StandardCanFinish"), holds("StandardFinishes"), holds("StandardNoPhpError"))
        )
    );
}

#[test]
fn check_that_stays_open_with_two_events_holds_with_one_event_and_more_operations() {
    let directory = std::env::current_dir().unwrap().join("target/audit-ladder");
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let limit = format!("if grep -q 'BatchSize == 2' Deep.tla && grep -q -e '> 16$' -e MergedRuntime Deep.tla; then {OUT_OF_MEMORY}; fi");
    fake_checker(&directory.join("bin"), &format!("#!/bin/sh\n{limit}\nexec '{}' \"$@\"\n", everystate.display()));

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--seconds", RUN_LIMIT_FOR_A_LOADED_MAC, "tests/php/audit/deep"])
        .arg(directory.join("output"))
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap();
    let report = report(&output.stdout);
    let class = &report["classes"][0];

    assert_eq!(class["batchSize"], 2);
    assert_eq!(class["maxOperations"], 8);
    assert_eq!(class["outcomes"][1]["check"], "StandardFinishes");
    assert_eq!(class["outcomes"][1]["verdict"], "holds");
    assert_eq!(class["outcomes"][1]["message"], "This answer is for one event in a batch and maxOperations = 16.");
    assert_eq!(class["outcomes"][2]["check"], "StandardNoOpenOperationAtTheEnd");
    assert_eq!(class["outcomes"][2]["verdict"], "violated");
    assert_eq!(class["outcomes"][2]["message"], "A run finishes with an open operation. This answer is for one event in a batch and maxOperations = 16.");
}
