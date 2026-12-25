use super::kit::{assert_verdict, outcome};
use twa_model::verdict::Verdict;

const NO_OPEN_OPERATION: &str = "StandardNoOpenOperationAtTheEnd";
const OPERATION: &str = "yield Workflow::executeActivity('greet');";
const BROKEN: &str = "No run of the model breaks the check. The check holds if";

#[test]
fn an_unknown_call_can_start_an_operation() {
    let outcome = outcome("assumed-command", &format!("$factory = {OPERATION} $factory->start();"), NO_OPEN_OPERATION);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, [format!("{BROKEN} the unknown form Call at src/Flow.php:41 in run sends no command.")]);
}

#[test]
fn a_library_without_the_sdk_starts_no_operation() {
    assert_verdict("assumed-library", &format!("{OPERATION} \\Carbon\\Carbon::hasMacro('start');"), NO_OPEN_OPERATION, Verdict::Holds);
}

#[test]
fn a_library_with_a_function_of_the_workflow_can_start_an_operation() {
    let body = format!("{OPERATION} \\Carbon\\Carbon::macro('start', static fn() => Workflow::executeActivity('greet'));");

    assert_verdict("assumed-function", &body, NO_OPEN_OPERATION, Verdict::Undetermined);
}

#[test]
fn an_unknown_value_can_be_a_promise_without_an_end() {
    let outcome = outcome("assumed-wait", &format!("$factory = {OPERATION} yield $factory->start();"), "StandardFinishes");

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, [format!("{BROKEN} the unknown value that the code waits for at src/Flow.php:41 in run is ready.")]);
}

#[test]
fn a_result_with_a_promise_is_unknown() {
    assert_verdict(
        "assumed-result",
        &format!("$promise = Workflow::async(static function () {{ {OPERATION} }}); yield $promise; return [$promise];"),
        "StandardFinishes",
        Verdict::Holds,
    );
}

#[test]
fn an_operation_that_starts_only_after_an_unknown_value_fails_is_open() {
    let body = "try { yield (new \\Missing())->pay(); } catch (\\Throwable $error) { yield Workflow::executeActivity('refund'); } return 1;";
    let outcome = outcome("assumed-start", body, "StandardStarts_refund");

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(
        outcome.reasons,
        [
            "No run of the model gets to the state that the check looks for. This is certain only if the unknown value that the code waits for at src/Flow.php:41 in run is ready."
        ]
    );
}

#[test]
fn an_error_that_the_tool_assumes_away_does_not_open_a_start() {
    let body = "\\Carbon\\Carbon::hasMacro('start'); yield Workflow::await(fn() => false); yield Workflow::executeActivity('refund');";

    assert_verdict("assumed-error", body, "StandardStarts_refund", Verdict::Violated);
}
