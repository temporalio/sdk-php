use super::kit::{assert_verdict, one, outcome, outcomes};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardNoPhpError";
const UNKNOWN: &str = "$number = yield Workflow::executeActivity('greet');";

#[test]
fn a_known_operand_is_violated_with_the_line_and_the_text() {
    let outcome = outcome("error-known", "yield Workflow::timer(1); return 7 % 0;", CHECK);

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, ["PHP raises DivisionByZeroError at src/Flow.php:41 in run: Modulo by zero"]);
}

#[test]
fn a_known_zero_under_an_unknown_number_is_violated() {
    assert_verdict("error-zero", &format!("{UNKNOWN} return $number / 0;"), CHECK, Verdict::Violated);
}

#[test]
fn an_error_behind_an_unknown_condition_is_possible() {
    let outcome = outcome("error-behind", &format!("{UNKNOWN} if ($number > 5) {{ return 7 % 0; }}"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(
        outcome.reasons,
        ["PHP raises DivisionByZeroError at src/Flow.php:41 in run: Modulo by zero", "the unknown condition at src/Flow.php:41 in run is true"]
    );
}

#[test]
fn an_unknown_divisor_is_possible() {
    let outcome = outcome("error-divisor", &format!("{UNKNOWN} return 7 % $number;"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(
        outcome.reasons,
        ["PHP raises DivisionByZeroError at src/Flow.php:41 in run: Modulo by zero", "the unknown condition at src/Flow.php:41 in run is true"]
    );
}

#[test]
fn unknown_types_are_one_sentence() {
    let outcome = outcome("error-type", &format!("{UNKNOWN} return [$number + 1, $number + 2, $number + 3];"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["No run of the model breaks the check. The check holds if + at src/Flow.php:41 in run raises no error."]);
}

#[test]
fn a_caught_error_holds() {
    assert_verdict("error-caught", "try { yield Workflow::timer(7 % 0); } catch (\\DivisionByZeroError) { }", CHECK, Verdict::Holds);
}

#[test]
fn a_wrong_use_of_the_sdk_has_its_place() {
    let body = "yield Workflow::newActivityStub(\\Greetings\\Greeter::class)->absent();";
    let outcome = outcome("error-stub", body, CHECK);
    let message = "The given stub class \"Greetings\\Greeter\" does not contain an activity method named \"absent\"";

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, [format!("PHP raises BadMethodCallException at src/Flow.php:41 in run: {message}")]);
}

#[test]
fn an_error_in_an_inlined_call_has_the_place_of_its_own_routine() {
    let outcome = outcome("error-inlined", "$rest = static fn($number) =>\n$number % 0; return $rest(7);", CHECK);

    assert_eq!(outcome.reasons, ["PHP raises DivisionByZeroError at src/Flow.php:42 in {closure:Greetings\\Flow\\Flow::run():41}: Modulo by zero"]);
}

#[test]
fn a_time_limit_of_years_stops_no_search() {
    let body = "yield Workflow::executeActivity('greet', [], ActivityOptions::new()->withStartToCloseTimeout(CarbonInterval::years(2)));";

    assert_verdict("error-years", body, CHECK, Verdict::Holds);
}

#[test]
fn the_checks_that_one_error_breaks_have_the_same_reason() {
    let outcomes = outcomes("error-shared", "throw new \\TypeError('no');");
    let reason = ["PHP raises TypeError: no"];

    assert_eq!(one(&outcomes, "StandardNoPhpError").reasons, reason);
    assert_eq!(one(&outcomes, "StandardFinishes").reasons, reason);
    assert_eq!(one(&outcomes, "StandardCanFinish").reasons, reason);
}
