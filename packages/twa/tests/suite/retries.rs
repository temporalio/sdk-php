use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const THROWS: &str = "throw new \\RuntimeException('closed');";
const FINAL: &str = "throw new ApplicationFailure('closed', 'Closed', true);";
const FOUND: &str = "PHP raises an error in the workflow code.";
const ENDLESS: &str = "A run of the workflow does not finish when each signal and update of the world arrives.";
const GIVE: &str = r#"Give the option "failures": {"pay": []} for no failure, or ["<message>"] in the place of [] for a failure that occurs."#;
const RUN_TIMEOUT: &str = "a run timeout of the client";
const NOT_FOUND: &str = "an implementation that throws it with nonRetryable, and the tool finds no implementation in the project";

fn file(project: &Path, name: &str, text: &str) {
    std::fs::write(project.join(format!("src/{name}.php")), format!("<?php\nnamespace App;\n{text}")).unwrap();
}

fn project(name: &str, options: &str) -> PathBuf {
    let project = PathBuf::from("target").join(format!("retries-{name}"));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#).unwrap();
    std::os::unix::fs::symlink(crate::support::project().canonicalize().unwrap().join("vendor"), project.join("vendor")).unwrap();
    file(&project, "Bank", "#[\\Temporal\\Activity\\ActivityInterface]\ninterface Bank { public function pay(): void; }\n");
    file(&project, "Closed", "final class Closed extends \\RuntimeException {}\n");
    let workflow = format!(
        "use Temporal\\Activity\\ActivityOptions;
use Temporal\\Common\\RetryOptions;
use Temporal\\Workflow;
#[Workflow\\WorkflowInterface]
final class PayWorkflow
{{
    #[Workflow\\WorkflowMethod]
    public function run(): \\Generator
    {{
        $bank = Workflow::newActivityStub(Bank::class, ActivityOptions::new()->withStartToCloseTimeout(5){options});
        try {{
            yield $bank->pay();
        }} catch (\\Throwable) {{
            intdiv(1, 0);
        }}
    }}
}}
"
    );
    file(&project, "PayWorkflow", &workflow);

    project
}

fn implementation(project: &Path, body: &str) {
    let text = format!(
        "use Temporal\\Activity;
use Temporal\\Exception\\Failure\\ApplicationFailure;
final class BankActivity implements Bank
{{
    public function __construct(private Ledger $ledger) {{}}
    public function pay(): void
    {{
        {body}
    }}
    private function refuse(): void {{ {FINAL} }}
}}
"
    );
    file(project, "BankActivity", &text);
}

fn verdict(project: &Path) -> (String, String) {
    verdict_of(project, "StandardNoPhpError")
}

fn verdict_of(project: &Path, check: &str) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(project).arg(project.join("output")).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let outcomes = report["classes"][0]["outcomes"].as_array().unwrap();
    let outcome = outcomes.iter().find(|outcome| outcome["check"] == check).unwrap();

    (outcome["verdict"].as_str().unwrap().into(), outcome["message"].as_str().unwrap_or_default().into())
}

fn found(name: &str, options: &str, body: &str) -> (String, String) {
    let project = project(name, options);
    implementation(&project, body);

    verdict(&project)
}

fn violated() -> (String, String) {
    ("violated".into(), FOUND.into())
}

fn possible(needs: &str) -> (String, String) {
    ("possible".into(), format!("{FOUND} The run needs a failure of pay. An ApplicationFailure needs {needs}. {GIVE}"))
}

#[test]
fn usual_exception_with_endless_retries_needs_a_run_timeout() {
    assert_eq!(found("usual", "", THROWS), possible(RUN_TIMEOUT));
}

#[test]
fn zero_attempts_are_endless_retries() {
    assert_eq!(found("zero", "->withRetryOptions(RetryOptions::new()->withMaximumAttempts(0))", THROWS), possible(RUN_TIMEOUT));
}

#[test]
fn retryable_application_failure_with_endless_retries_needs_a_run_timeout() {
    assert_eq!(found("retryable", "", "throw new ApplicationFailure('closed', 'Closed', false);"), possible(RUN_TIMEOUT));
}

#[test]
fn final_failure_ends_the_retries() {
    assert_eq!(found("final", "", FINAL), violated());
}

#[test]
fn final_failure_in_a_method_ends_the_retries() {
    assert_eq!(found("method", "", "$this->refuse();"), violated());
}

#[test]
fn final_failure_that_the_code_can_catch() {
    let needs = "an implementation that throws it with nonRetryable, and a catch can take the failure of BankActivity.php:10, or a run timeout of the client";

    assert_eq!(found("caught", "", "try { throw new ApplicationFailure('closed', 'Closed', true); } catch (\\Throwable) {}"), possible(needs));
}

#[test]
fn final_failure_of_a_subclass_ends_the_retries() {
    let project = project("subclass", "");
    let text = "use Temporal\\Exception\\Failure\\ApplicationFailure;
final class Refused extends ApplicationFailure
{
    public function __construct(string $message) { parent::__construct($message, self::class, nonRetryable: true); }
}
";
    file(&project, "Refused", text);
    implementation(&project, "throw new Refused('closed');");

    assert_eq!(verdict(&project), violated());
}

#[test]
fn unread_call_of_the_implementation_is_named() {
    let needs = "an implementation that throws it with nonRetryable, and the tool does not read the code of post() in BankActivity.php:10, or a run timeout of the client";

    assert_eq!(found("unread", "", "$this->ledger->post();"), possible(needs));
}

#[test]
fn result_from_another_process_is_named() {
    let needs = "an implementation that throws it with nonRetryable, and the tool does not read the code of doNotCompleteOnReturn() in BankActivity.php:10, or a run timeout of the client";

    assert_eq!(found("outside", "", "Activity::doNotCompleteOnReturn();"), possible(needs));
}

#[test]
fn heartbeat_of_the_implementation_throws_no_final_failure() {
    assert_eq!(found("heartbeat", "", "Activity::heartbeat(strtoupper('half'));"), possible(RUN_TIMEOUT));
}

#[test]
fn absent_implementation_is_named() {
    assert_eq!(verdict(&project("absent", "")), possible(&format!("{NOT_FOUND}, or {RUN_TIMEOUT}")));
}

#[test]
fn last_attempt_ends_the_retries_without_an_implementation() {
    assert_eq!(verdict(&project("last", "->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3))")), violated());
}

#[test]
fn window_ends_the_retries_without_an_implementation() {
    assert_eq!(verdict(&project("window", "->withScheduleToCloseTimeout(60)")), violated());
}

#[test]
fn queue_limit_fails_an_activity_that_throws_nothing() {
    assert_eq!(found("queue", "->withScheduleToStartTimeout(60)", ""), violated());
}

#[test]
fn listed_exception_that_the_implementation_throws_ends_the_retries() {
    let options = "->withRetryOptions(RetryOptions::new()->withNonRetryableExceptions([Closed::class]))";

    assert_eq!(found("listed", options, "throw new Closed('closed');"), violated());
}

#[test]
fn listed_type_of_an_application_failure_ends_the_retries() {
    let options = "->withRetryOptions(RetryOptions::new()->withNonRetryableExceptions(['Closed']))";

    assert_eq!(found("type", options, "throw new ApplicationFailure('closed', 'Closed', false);"), violated());
}

#[test]
fn listed_parent_of_the_exception_does_not_end_the_retries() {
    let options = "->withRetryOptions(RetryOptions::new()->withNonRetryableExceptions([\\RuntimeException::class]))";

    assert_eq!(found("parent", options, "throw new Closed('closed');"), possible("an exception of nonRetryableExceptions"));
}

#[test]
fn unknown_attempts_are_named() {
    let project = project("attempts", "->withRetryOptions(RetryOptions::new()->withMaximumAttempts((int) \\getenv('ATTEMPTS')))");
    implementation(&project, THROWS);

    assert_eq!(verdict(&project), possible("a value of withMaximumAttempts() that permits it"));
}

#[test]
fn given_failure_is_no_assumption() {
    let project = project("given", "");
    implementation(&project, THROWS);
    std::fs::write(project.join("options.json"), r#"{"standard": true, "failures": {"pay": ["closed"]}}"#).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(&project)
        .arg("App\\PayWorkflow")
        .arg(project.join("output"))
        .arg(project.join("options.json"))
        .output()
        .unwrap();
    let outcomes: Value = serde_json::from_slice(&output.stdout).unwrap();
    let outcome = outcomes.as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardNoPhpError").unwrap();

    assert_eq!(outcome["verdict"], "violated");
}

fn endless_after_a_failure(name: &str, body: &str) -> (String, String) {
    let project = project(name, "");
    let workflow = std::fs::read_to_string(project.join("src/PayWorkflow.php")).unwrap();
    std::fs::write(project.join("src/PayWorkflow.php"), workflow.replace("intdiv(1, 0);", "while (true) { yield Workflow::timer(5); }")).unwrap();
    implementation(&project, body);

    verdict_of(&project, "StandardFinishes")
}

#[test]
fn endless_loop_after_an_assumed_failure_is_possible() {
    let (verdict, message) = endless_after_a_failure("loop-assumed", THROWS);

    assert_eq!(verdict, "possible");
    assert_eq!(message, format!("{ENDLESS} The run needs a failure of pay. An ApplicationFailure needs {RUN_TIMEOUT}. {GIVE}"));
}

#[test]
fn endless_loop_after_a_final_failure_is_violated() {
    let (verdict, _) = endless_after_a_failure("loop-final", FINAL);

    assert_eq!(verdict, "violated");
}
