use crate::support::{OUT_OF_MEMORY, project};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use twa::Project;

fn temporary(name: &str) -> PathBuf {
    let directory = twa::temp_directory(name).unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn runner(flags: &[&str], rules: &Path, output: &Path) -> (Option<i32>, String) {
    let result = Command::new(env!("CARGO_BIN_EXE_twa")).arg("test").args(flags).arg(project()).arg(rules).arg(output).output().unwrap();

    (result.status.code(), String::from_utf8(result.stdout).unwrap())
}

fn rule_file(directory: &Path, methods: &str) -> PathBuf {
    let path = directory.join("SmallTest.php");
    let source = format!(
        r#"<?php

declare(strict_types=1);

namespace App\Rules;

use App\ContinueAsNewWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class SmallTest
{{
    private const LAST = 'last';

    private function world(): World
    {{
        return World::of(ContinueAsNewWorkflow::class)->withArguments(self::LAST, 2, 2)->withArguments('more', 1, 2);
    }}
{methods}}}
"#
    );
    std::fs::write(&path, source).unwrap();
    path
}

fn rule_directory(name: &str, flags: &[&str], directory: &str) -> (Option<i32>, String) {
    let output = temporary(name);
    let result = Command::new(env!("CARGO_BIN_EXE_twa")).arg("test").args(flags).args([".", directory]).arg(&output).current_dir(project()).output().unwrap();
    std::fs::remove_dir_all(&output).unwrap();

    (result.status.code(), String::from_utf8(result.stdout).unwrap().replace(&output.display().to_string(), "<output>"))
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(project().join("../expected").join(name)).unwrap()
}

#[test]
fn rule_files_pass() {
    let (code, stdout) = rule_directory("rules", &["--run"], "rules");

    let report: Value = serde_json::from_str(&stdout).unwrap();
    let actual: Vec<(String, bool)> = report["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| (format!("{}::{}", test["class"].as_str().unwrap(), test["method"].as_str().unwrap()), test["passed"] == true))
        .collect();
    let expected: Vec<(String, bool)> = [
        "ContinueAsNewRulesTest::testSomePageContinues",
        "ContinueAsNewRulesTest::testLastPageDoesNotContinue",
        "ContinueAsNewRulesTest::testNextRunGetsTheNextPage",
        "MoneyBatchRulesTest::testDepositGetsTheBalance",
        "MoneyTransferRulesTest::testDepositFollowsTheWithdrawal",
        "MoneyTransferRulesTest::testTransferEnds",
        "MoneyTransferRulesTest::testTransferCanFail",
        "MoneyTransferRulesTest::testFailedDepositKeepsTheMoney",
        "MoneyTransferRulesTest::testNextStepClosesTheDeposit",
        "MoneyTransferRulesTest::testFinishedTransferHasNoOpenDeposit",
        "MoneyTransferRulesTest::testCompletedDepositFollowsOneWithdrawal",
        "MoneyTransferRulesTest::testDepositGetsTheSum",
        "MoneyTransferRulesTest::testWithdrawalWithoutResultFailsTheTransfer",
        "MoneyTransferRulesTest::testCaseWithoutResultsFailsTheTransfer",
        "MoneyTransferRulesTest::testTransferIsSound",
        "OutcomeTest::testKnownResult",
        "OutcomeTest::testCanFinishWithOpenActivity",
        "QueryRulesTest::testQueryGivesTheCountAtTheEnd",
        "QueryRulesTest::testQueryAddsItsArgument",
        "SentSignalRulesTest::testParentSignalsTheChildOnce",
        "SentSignalRulesTest::testSignalGoesToTheChild",
        "SentSignalRulesTest::testNoSignalGoesToAnExternalWorkflow",
        "StandardChecksTest::testFinishedRunReceivedTheSignal",
        "TripBookingRulesTest::testFailedTripCancelsTheHotel",
        "TripBookingRulesTest::testHotelIsCancelledOnlyAfterTheBooking",
        "TripBookingRulesTest::testFailedFlightLeadsToTheCancelOfTheCar",
        "UnpackingRulesTest::testCompletedTransferMovesTheAmount",
        "UpdateRulesTest::testPriceHasOneOutcome",
        "UpdateRulesTest::testZeroIsNeverAccepted",
        "UpdateRulesTest::testValidatorRejectsZero",
        "UpdateRulesTest::testUpdateCompletes",
        "UpdateRulesTest::testUpdateFails",
        "UpdateRulesTest::testTotalIsKnown",
    ]
    .iter()
    .map(|name| (format!("App\\Rules\\{name}"), true))
    .collect();
    assert_eq!((code, actual), (Some(0), expected));
}

#[test]
fn reader_gives_the_options_of_each_assertion() {
    let project = Project::open(&project()).unwrap();
    let mut paths: Vec<PathBuf> = ["rules", "violations"]
        .iter()
        .flat_map(|directory| std::fs::read_dir(crate::support::project().join(directory)).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    let read: Vec<String> =
        paths.iter().flat_map(|path| twa::read(&project, path).unwrap().assertions).map(|assertion| assertion.options.to_string()).collect();

    assert_eq!(read, expected("rule-options.jsonl").lines().collect::<Vec<_>>());
}

#[test]
fn violations_in_json() {
    let (code, stdout) = rule_directory("violations-json", &["--run"], "violations");

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    assert_eq!((code, report), (Some(1), serde_json::from_str::<Value>(&expected("violations.json")).unwrap()));
}

#[test]
fn violations_in_text() {
    assert_eq!(rule_directory("violations-text", &["--run", "--text"], "violations"), (Some(1), expected("violations.txt")));
}

#[test]
fn unknown_construct_is_an_error_of_the_test() {
    let directory = temporary("unknown");
    let path = rule_file(
        &directory,
        r#"
    public function testEachTuple(): void
    {
        foreach (['last', 'more'] as $name) {
            $this->world()->onlyArguments($name)->assertCanFinish();
        }
    }
"#,
    );

    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    let expected = json!({
        "tests": [{
            "file": path.display().to_string(),
            "class": "App\\Rules\\SmallTest",
            "method": "testEachTuple",
            "line": 20,
            "passed": false,
            "assertions": [],
            "error": format!("The rule file {}:22 uses a foreach statement, which the runner does not read.", path.display())
        }],
        "summary": { "tests": 1, "passed": 0, "failed": 0, "errors": 1, "seconds": 0 }
    });
    assert_eq!((code, report), (Some(2), expected));
}

#[test]
fn private_method_is_not_a_test() {
    let directory = temporary("private");
    let path = rule_file(
        &directory,
        r#"
    private function testHidden(): void
    {
        $this->world()->assertCanFinish();
    }
"#,
    );

    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    assert_eq!((code, report), (Some(0), json!({"tests": [], "summary": { "tests": 0, "passed": 0, "failed": 0, "errors": 0, "seconds": 0 }})));
}

#[test]
fn refused_world_needs_the_run_flag() {
    let path = project().join("rules/UnpackingRulesTest.php");
    let output = temporary("refused");

    let (code, stdout) = runner(&[], &path, &output);
    std::fs::remove_dir_all(&output).unwrap();

    let report: Value = serde_json::from_str(&stdout).unwrap();
    let errors: Vec<(&str, &str)> =
        report["tests"].as_array().unwrap().iter().map(|test| (test["method"].as_str().unwrap(), test["error"].as_str().unwrap())).collect();
    let refusal = "Unsupported argument unpacking in UnpackingWorkflow.php:29. To check this code, give the option \"engine\": \"run\".";
    assert_eq!((code, errors), (Some(2), vec![("testCompletedTransferMovesTheAmount", refusal)]));
}

#[test]
fn text_report_of_a_rule_file() {
    let directory = temporary("text");
    let path = rule_file(
        &directory,
        r#"
    public function testSomePageContinues(): void
    {
        $this->world()->assertReachable(Run::status('continued'));
    }

    public function testNoPageContinues(): void
    {
        $world = $this->world();
        $world->assertNever(Run::status('continued'));
    }

    public function testEachTupleCanFinish(): void
    {
        foreach (['last', 'more'] as $name) {
            $this->world()->onlyArguments($name)->assertCanFinish();
        }
    }
"#,
    );

    let (code, stdout) = runner(&["--text"], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let file = path.display();
    let project = project();
    let project = project.display();
    let output = directory.join("output");
    let output = output.display();
    let expected = format!(
        r#"ok      App\Rules\SmallTest::testSomePageContinues
FAILED  App\Rules\SmallTest::testNoPageContinues
  {file}:28
  violated      testNoPageContinues: The rule testNoPageContinues is violated.
      In the last state of the trace: status = continued
      1. start(1, 2)
         -> ExecuteActivity process(1) at workflows/ContinueAsNewWorkflow.php:18
      2. the result null of process
         -> ContinueAsNew ContinueAsNew(2, 2) at workflows/ContinueAsNewWorkflow.php:24
  Repeat the check: twa check --text '{project}' 'App\ContinueAsNewWorkflow' '{output}/test-2' '{output}/test-2.json'
ERROR   App\Rules\SmallTest::testEachTupleCanFinish
  The rule file {file}:33 uses a foreach statement, which the runner does not read.

3 tests: 1 passed, 1 failed, 1 errors
"#
    );
    assert_eq!((code, stdout), (Some(1), expected));
}

fn repeat_options(name: &str, flags: &[&str], method: &str) -> String {
    let directory = temporary(name);
    let path = rule_file(&directory, &format!("public function testRepeat(): void {{ {method}; }}"));
    runner(flags, &path, &directory.join("output"));
    let options = std::fs::read_to_string(directory.join("output/test-1.json")).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    options
}

#[test]
fn repeat_options_are_the_options_of_the_assertion() {
    let options = repeat_options("repeat", &[], "$this->world()->assertNever(Run::status('continued'))");

    assert_eq!(options, r#"{"arguments":{"last":[2,2],"more":[1,2]},"rules":{"testRepeat":{"never":{"status":"continued"}}},"seconds":60}"#);
}

#[test]
fn repeat_options_of_a_run_name_the_run_engine() {
    let options = repeat_options("repeat-run", &["--run"], "World::of(\\App\\Refused\\UnpackingWorkflow::class)->withMaxOperations(1)->assertFinishes()");

    assert_eq!(options, r#"{"maxOperations":1,"standard":true,"engine":"run","seconds":60}"#);
}

#[test]
fn exit_code_for_undetermined_test() {
    let directory = temporary("bound");
    let path = rule_file(
        &directory,
        r#"
    public function testFinish(): void
    {
        $this->world()->withMaxOperations(0)->assertEventually(Run::status('completed'));
    }
"#,
    );
    let code = runner(&[], &path, &directory.join("output")).0;
    std::fs::remove_dir_all(&directory).unwrap();
    assert_eq!(code, Some(3));
}

#[test]
fn exit_code_for_vacuous_test() {
    let directory = temporary("vacuous");
    let path = rule_file(
        &directory,
        r#"
    public function testFailure(): void
    {
        $this->world()->assertWhen(Run::status('failed'), Run::status('completed'));
    }
"#,
    );

    let (code, stdout) = runner(&["--text"], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let file = path.display();
    let project = project();
    let project = project.display();
    let output = directory.join("output");
    let output = output.display();
    let expected = format!(
        r#"FAILED  App\Rules\SmallTest::testFailure
  {file}:22
  vacuous       testFailureApplies: The condition of the rule testFailure never holds: {{"status":"failed"}}. Give the options that make it hold: "signals", "failures", "results" or "cancellable" for more events, or a larger "maxOperations".
      This part of the rule never becomes true: {{"status":"failed"}}
  Repeat the check: twa check --text '{project}' 'App\ContinueAsNewWorkflow' '{output}/test-1' '{output}/test-1.json'

1 tests: 0 passed, 1 failed, 0 errors
"#
    );
    assert_eq!((code, stdout), (Some(1), expected));
}

#[test]
fn exit_code_for_failure_after_undetermined_test() {
    let directory = temporary("failed-after-bound");
    let path = rule_file(
        &directory,
        r#"
    public function testFinish(): void
    {
        $this->world()->withMaxOperations(0)->assertEventually(Run::status('completed'));
    }

    public function testNoPageContinues(): void
    {
        $this->world()->assertNever(Run::status('continued'));
    }
"#,
    );
    let code = runner(&[], &path, &directory.join("output")).0;
    std::fs::remove_dir_all(&directory).unwrap();
    assert_eq!(code, Some(1));
}

fn delivery_options(name: &str, workflow: &str, call: &str) -> Value {
    let directory = temporary(name);
    let path = rule_file(&directory, &format!("public function testDelivery() {{ World::of(\\App\\{workflow}::class)->{call}->assertCanFinish(); }}"));
    let options = twa::read(&Project::open(&project()).unwrap(), &path).unwrap().assertions[0].options.clone();
    std::fs::remove_dir_all(&directory).unwrap();
    options
}

#[test]
fn signal_without_a_list_has_one_delivery() {
    assert_eq!(delivery_options("exit", "SignalWorkflow", "withSignals('exit')"), json!({"signals":{"exit":[[]]},"standard":true}));
}

#[test]
fn update_without_a_list_has_one_delivery() {
    assert_eq!(delivery_options("update", "Run\\HandlerOrderWorkflow", "withUpdates('update')"), json!({"updates":{"update":[[]]},"standard":true}));
}

fn check_error(name: &str, call: &str, expected: &str) {
    let directory = temporary(name);
    let path = directory.join("DeliveryTest.php");
    std::fs::write(&path, format!("<?php\nnamespace Review;\nclass DeliveryTest {{ function testDelivery() {{\n{call}->assertCanFinish();\n}} }}")).unwrap();
    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!((code, &report["tests"][0]["error"]), (Some(2), &json!(format!("The rule file {}:{expected}", path.display()))));
}

#[test]
fn signal_needs_one_argument() {
    check_error(
        "signal-required",
        "\\Temporal\\Twa\\World::of(\\App\\SignalWorkflow::class)\n->withSignals('addName')",
        "5 calls withSignals() with too few arguments for addName(). The method needs 1 argument",
    );
}

#[test]
fn registered_signal_needs_one_argument() {
    check_error(
        "registered-signal-required",
        "\\Temporal\\Twa\\World::of(\\App\\Messages\\RegisteredSignalWorkflow::class)\n->withSignals('addName')",
        "5 calls withSignals() with too few arguments for the handler of addName. The handler needs 1 argument",
    );
}

#[test]
fn update_needs_two_arguments() {
    check_error(
        "update-required",
        "\\Temporal\\Twa\\World::of(\\App\\ClusterWorkflow::class)\n->withUpdates('assign')",
        "5 calls withUpdates() with too few arguments for assign(). The method needs 2 arguments",
    );
}

#[test]
fn signal_delivery_needs_a_list() {
    check_error(
        "signal-list",
        "\\Temporal\\Twa\\World::of(\\App\\SignalWorkflow::class)\n->withSignals('addName', 'Anna')",
        "5 calls withSignals() with an invalid delivery. Each delivery is a list of arguments. Use withSignals('addName', ['Anna'])",
    );
}

#[test]
fn signal_case_needs_a_list() {
    check_error(
        "signal-case",
        "\\Temporal\\Twa\\World::of(\\App\\SignalWorkflow::class)\n->onlySignals('addName', 'Anna')",
        "5 calls onlySignals() with an invalid delivery. Each delivery is a list of arguments. Use onlySignals('addName', ['Anna'])",
    );
}

#[test]
fn missing_world_import() {
    check_error(
        "import-world",
        "World::of(\\App\\SignalWorkflow::class)",
        "4 uses the call Review\\World::of(), which the runner does not read. The import is missing. Add use Temporal\\Twa\\World;",
    );
}

#[test]
fn failures_need_strings() {
    check_error(
        "failure-string",
        "\\Temporal\\Twa\\World::of(\\App\\SignalWorkflow::class)->withFailures('send', 1)",
        "4 calls withFailures() with an invalid failure. Use a message or an array with the keys class, message, type or nonRetryable for each failure",
    );
}

#[test]
fn failure_with_a_class() {
    let directory = temporary("failure-class");
    let path = directory.join("GivenKindTest.php");
    let world =
        "\\Temporal\\Twa\\World::of(\\App\\Failures\\GivenKindWorkflow::class)->withResults('pay', 'done')->withFailures('pay', ['class' => 'TimeoutFailure'])";
    let rule = "assertReachable(\\Temporal\\Twa\\Run::result()->equals('timeout 1'))";
    std::fs::write(&path, format!("<?php\nnamespace Review;\nclass GivenKindTest {{ function testTimeout() {{\n{world}->{rule};\n}} }}")).unwrap();
    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();
    let report: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["tests"][0]["passed"], json!(true));
}

#[test]
fn argument_names_need_strings() {
    check_error(
        "argument-string",
        "\\Temporal\\Twa\\World::of(\\App\\SignalWorkflow::class)->onlyArguments(1)",
        "4 uses the method onlyArguments() with a value that is not a string, which the runner does not read.",
    );
}

#[test]
fn counts_need_integers() {
    check_error(
        "count-integer",
        "\\Temporal\\Twa\\World::of(\\App\\SignalWorkflow::class)->withMaxMessages(-1)",
        "4 calls withMaxMessages() with an invalid count. Use an integer of 0 or more",
    );
}

#[test]
fn rule_directory_with_a_link_loop_is_read_once() {
    let directory = temporary("links");
    let rules = directory.join("rules");
    std::fs::create_dir_all(&rules).unwrap();
    let path = rule_file(
        &rules,
        r#"
    public function testEachTuple(): void
    {
        foreach (['last', 'more'] as $name) {
            $this->world()->onlyArguments($name)->assertCanFinish();
        }
    }
"#,
    );
    std::os::unix::fs::symlink(".", rules.join("again")).unwrap();

    let (code, stdout) = runner(&[], &rules, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    let expected = json!({
        "tests": [{
            "file": path.display().to_string(),
            "class": "App\\Rules\\SmallTest",
            "method": "testEachTuple",
            "line": 20,
            "passed": false,
            "assertions": [],
            "error": format!("The rule file {}:22 uses a foreach statement, which the runner does not read.", path.display())
        }],
        "summary": { "tests": 1, "passed": 0, "failed": 0, "errors": 1, "seconds": 0 }
    });
    assert_eq!((code, report), (Some(2), expected));
}

#[test]
fn helper_that_calls_itself_is_an_error_of_the_test() {
    let directory = temporary("recursion");
    let path = rule_file(
        &directory,
        r#"
    private function again(): World
    {
        return $this->again();
    }

    public function testAgain(): void
    {
        $this->again()->assertCanFinish();
    }
"#,
    );

    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    let expected = json!({
        "tests": [{
            "file": path.display().to_string(),
            "class": "App\\Rules\\SmallTest",
            "method": "testAgain",
            "line": 25,
            "passed": false,
            "assertions": [],
            "error": format!("The rule file {}:22 uses a recursive call, which the runner does not read.", path.display())
        }],
        "summary": { "tests": 1, "passed": 0, "failed": 0, "errors": 1, "seconds": 0 }
    });
    assert_eq!((code, report), (Some(2), expected));
}

#[test]
fn array_keys_at_the_largest_integer() {
    let directory = temporary("largest-key");
    let path = rule_file(
        &directory,
        r#"
    public function testLargestKey(): void
    {
        World::of(\App\TripBookingWorkflow::class)->withArguments('a', [9223372036854775807 => 'Anna'])->assertCanFinish();
    }

    public function testItemAfterTheLargestKey(): void
    {
        World::of(\App\TripBookingWorkflow::class)->withArguments('a', [9223372036854775807 => 'Anna', 'Bob'])->assertCanFinish();
    }
"#,
    );

    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    let test = |method: &str, line: u32, error: String| json!({ "file": path.display().to_string(), "class": "App\\Rules\\SmallTest", "method": method, "line": line, "passed": false, "assertions": [], "error": error });
    let expected = json!({
        "tests": [
            test("testLargestKey", 20, "The option \"arguments\" contains the number 9223372036854775807. The model has only integers from -2147483647 to 2147483647. Give the option \"engine\": \"run\".".into()),
            test("testItemAfterTheLargestKey", 25, format!("The rule file {}:27 uses an array item after the key 9223372036854775807, which the runner does not read.", path.display()))
        ],
        "summary": { "tests": 2, "passed": 0, "failed": 0, "errors": 2, "seconds": 0 }
    });
    assert_eq!((code, report), (Some(2), expected));
}

#[test]
fn negation_of_the_smallest_integer_is_an_error_of_the_test() {
    let directory = temporary("smallest-negation");
    let path = rule_file(
        &directory,
        r#"
    public function testNegation(): void
    {
        World::of(\App\TripBookingWorkflow::class)->withArguments('a', -\App\Limits\Numbers::SMALLEST)->assertCanFinish();
    }
"#,
    );

    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    std::fs::remove_dir_all(&directory).unwrap();

    let mut report: Value = serde_json::from_str(&stdout).unwrap();
    report["summary"]["seconds"] = json!(0);
    let expected = json!({
        "tests": [{
            "file": path.display().to_string(),
            "class": "App\\Rules\\SmallTest",
            "method": "testNegation",
            "line": 20,
            "passed": false,
            "assertions": [],
            "error": format!("The rule file {}:22 uses a negation of -9223372036854775808, which the runner does not read.", path.display())
        }],
        "summary": { "tests": 1, "passed": 0, "failed": 0, "errors": 1, "seconds": 0 }
    });
    assert_eq!((code, report), (Some(2), expected));
}

#[test]
fn time_and_memory_limits_of_the_whole_command() {
    let directory = temporary("limits");
    let path = rule_file(
        &directory,
        r#"
    public function testFinishes(): void
    {
        $this->world()->assertCanFinish();
    }
"#,
    );
    let limited = |flags: &[&str]| {
        let output = directory.join(flags.join(""));
        let (code, stdout) = runner(flags, &path, &output);
        let mut report: Value = serde_json::from_str(&stdout).unwrap();
        report["summary"]["seconds"] = json!(0);
        let repeated: Value = serde_json::from_slice(&std::fs::read(output.join("test-1.json")).unwrap()).unwrap();
        (code, report["tests"][0]["assertions"][0]["message"].clone(), repeated["seconds"].clone(), repeated["memory"].clone())
    };
    let wrong = |flags: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("test").args(flags).arg(project()).arg(&path).arg(directory.join("wrong")).output().unwrap();
        (output.status.code(), String::from_utf8(output.stderr).unwrap())
    };
    let results = (limited(&["--seconds", "0"]), limited(&["--memory", "8"]), wrong(&["--seconds", "86401"]), wrong(&["--memory", "1048577"]));
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        results,
        (
            (Some(3), json!("The check stopped at the time limit of 0 seconds. Give the option maxOperations or a smaller world."), json!(0), Value::Null),
            (
                Some(3),
                json!("The check stopped at the memory limit of 8 MB before the model checker started. Give a memory limit of at least 256 MB."),
                json!(60),
                json!(8)
            ),
            (Some(2), "The option --seconds must be an integer from 0 to 86400. Example: --seconds 30.\n".to_string()),
            (Some(2), "The option --memory must be an integer from 2 to 1048576 MB. Example: --memory 1024.\n".to_string()),
        )
    );
}

#[test]
fn parallel_checks_share_the_memory_budget() {
    let directory = temporary("parallel");
    let path = rule_file(
        &directory,
        r#"
    public function testOne(): void
    {
        $this->world()->withMaxOperations(1)->assertCanFinish();
    }

    public function testTwo(): void
    {
        $this->world()->withMaxOperations(2)->assertCanFinish();
    }

    public function testThree(): void
    {
        $this->world()->withMaxOperations(3)->assertCanFinish();
    }

    public function testFour(): void
    {
        $this->world()->withMaxOperations(4)->assertCanFinish();
    }
"#,
    );
    let heaps = directory.join("heaps.log");
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let checker = directory.join("bin/everystate");
    std::fs::write(&checker, format!("#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\necho \"$6\" >> '{}'\n{OUT_OF_MEMORY}\n", heaps.display())).unwrap();
    std::fs::set_permissions(&checker, std::fs::Permissions::from_mode(0o755)).unwrap();

    Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("test")
        .arg(project())
        .arg(&path)
        .arg(directory.join("output"))
        .env("PATH", format!("{}:{}", directory.join("bin").display(), std::env::var("PATH").unwrap()))
        .output()
        .unwrap();

    let megabytes: Vec<u64> =
        std::fs::read_to_string(&heaps).unwrap().lines().map(|line| line.trim_start_matches("-Xmx").trim_end_matches('m').parse().unwrap()).collect();
    std::fs::remove_dir_all(&directory).unwrap();
    assert_eq!(megabytes, vec![192; 28]);
}

fn variadic_tests(name: &str, call: &str) -> Value {
    let directory = temporary(name);
    let path = directory.join("VariadicTest.php");
    std::fs::write(&path, format!("<?php\nuse Temporal\\Twa\\World;\nclass VariadicTest {{ function testVariadic() {{\n{call};\n}} }}")).unwrap();
    let (code, stdout) = runner(&[], &path, &directory.join("output"));
    let report: Value = serde_json::from_str(&stdout).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    json!([
        code,
        report["tests"][0]["error"],
        report["tests"][0]["assertions"].as_array().unwrap().iter().map(|assertion| json!([assertion["check"], assertion["verdict"]])).collect::<Vec<_>>()
    ])
}

#[test]
fn test_with_a_variadic_value_of_a_wrong_type() {
    let error = "The type int does not accept the type string at position 3 of the arguments in VariadicTailWorkflow.php:14. To check this code, give the option \"engine\": \"run\".";
    assert_eq!(
        variadic_tests("variadic-wrong", "World::of(\\App\\Unsupported\\VariadicTailWorkflow::class)->withArguments('bad', 'Ann', 1, 'x')->assertCanFinish()"),
        json!([2, error, []])
    );
}

#[test]
fn test_finds_a_php_error_after_a_check_of_a_variadic_parameter() {
    let found = json!([1, null, [["StandardNoPhpError", "violated"]]]);
    assert_eq!(
        variadic_tests("variadic-gate", "World::of(\\App\\Defects\\VariadicGateWorkflow::class)->withArguments('two', 1, 2)->assertNoPhpError()"),
        found
    );
}
