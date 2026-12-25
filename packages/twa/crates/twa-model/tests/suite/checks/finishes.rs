use super::kit::outcome;
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardFinishes";

#[test]
fn a_run_that_ends_after_each_message_came_once_holds() {
    let add = "$names = 0; Workflow::registerSignal('add', static function () use (&$names) { $names++; });";
    let exit = "$exit = false; Workflow::registerSignal('exit', static function () use (&$exit) { $exit = true; });";
    let body = format!("{add} {exit} yield Workflow::await(static function () use (&$exit) {{ return $exit; }});");
    let outcome = outcome("finishes-each", &body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn a_run_that_needs_a_message_twice_is_undetermined() {
    let add = "$names = 0; Workflow::registerSignal('add', static function () use (&$names) { $names++; });";
    let body = format!("{add} yield Workflow::await(static function () use (&$names) {{ return $names === 2; }});");
    let outcome = outcome("finishes-twice", &body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["A run waits for a message after the last message of the world."]);
}

#[test]
fn a_run_that_ends_with_each_answer_of_an_unknown_condition_can_finish() {
    let outcome = outcome("finishes-choice", "yield Workflow::timer(\\rand() > 1 ? 1 : 2);", "StandardCanFinish");

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn a_run_that_ends_with_one_answer_of_an_unknown_condition_is_possible() {
    let outcome = outcome("finishes-one", "if (\\rand() > 1) { yield Workflow::await(static fn() => false); }", "StandardCanFinish");

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["the unknown condition at src/Flow.php:41 in run is false"]);
}

#[test]
fn a_loop_without_an_end_stops_at_a_bound() {
    let outcome = outcome("finishes-loop", "for ($i = 0; $i < 1; $i += 0) { }", CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["A bound stops a run: a task with more than 1000 steps."]);
}

#[test]
fn a_loop_that_waits_for_unknown_values_stops_at_a_bound() {
    let body = "$factory = yield Workflow::executeActivity('greet'); for ($i = 0; $i < 1; $i += 0) { yield $factory->start(); }";
    let outcome = outcome("finishes-unknown", body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["A bound stops a run: a task with more than 1000 steps."]);
}

#[test]
fn an_exception_in_a_callback_of_a_cancellation_stops_at_a_bound() {
    let scope = "$scope = Workflow::async(static function () { yield Workflow::timer(100); });";
    let body = format!("{scope} $scope->onCancel(static function () {{ throw new \\Exception('a'); }}); $scope->cancel();");
    let outcome = outcome("finishes-callback", &body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["A bound stops a run: a callback of onCancel() that throws an exception."]);
}

#[test]
fn a_validator_that_changes_the_workflow_stops_at_a_bound() {
    let validator = "static function () use (&$names) { $names = 1; }";
    let body = format!("$names = 0; Workflow::registerUpdate('add', static fn() => 1, {validator}); yield Workflow::timer(1);");
    let outcome = outcome("finishes-validator", &body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["A bound stops a run: a validator that changes the workflow."]);
}
