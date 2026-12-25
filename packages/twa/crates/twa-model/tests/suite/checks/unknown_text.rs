use super::kit::{assert_verdict, outcome};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardNoPhpError";
const KIND: &str = "$kind = yield Workflow::executeActivity('kind', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');";
const REASON: &str = "the result of kind is a text that the code does not name";

#[test]
fn an_error_that_needs_a_text_without_a_name_is_possible() {
    let outcome = outcome("text-match", &format!("{KIND} return match ($kind) {{ 'a' => 1, 'b' => 2 }};"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["PHP raises UnhandledMatchError at src/Flow.php:41 in run: Unhandled match case 'kind'", REASON]);
}

#[test]
fn an_error_of_a_text_that_is_not_in_a_list_is_possible() {
    let outcome = outcome("text-list", &format!("{KIND} if (!in_array($kind, ['a', 'b'], true)) {{ throw new \\TypeError('no'); }}"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["PHP raises TypeError: no", REASON]);
}

#[test]
fn an_error_of_a_text_with_a_name_is_violated() {
    assert_verdict("text-named", &format!("{KIND} if ($kind === 'a') {{ throw new \\TypeError('no'); }}"), CHECK, Verdict::Violated);
}

#[test]
fn an_error_that_no_text_changes_is_violated() {
    assert_verdict("text-each", &format!("{KIND} $kind === 'a'; throw new \\TypeError('no');"), CHECK, Verdict::Violated);
}

#[test]
fn an_error_of_a_signal_with_a_text_without_a_name_is_possible() {
    let vote = "Workflow::registerSignal('vote', function (string $vote) { return match ($vote) { 'up' => 1 }; });";
    let outcome = outcome("text-signal", &format!("{vote} yield Workflow::timer(5);"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(
        outcome.reasons,
        [
            "PHP raises UnhandledMatchError at src/Flow.php:41 in {closure:Greetings\\Flow\\Flow::run():41}: Unhandled match case 'vote'",
            "$vote of vote is a text that the code does not name"
        ]
    );
}

#[test]
fn an_operation_that_needs_a_text_without_a_name_starts() {
    let body = format!("{KIND} if ($kind !== 'a') {{ yield Workflow::executeActivity('pay'); }}");

    assert_verdict("text-starts", &body, "StandardStarts_pay", Verdict::Holds);
}
