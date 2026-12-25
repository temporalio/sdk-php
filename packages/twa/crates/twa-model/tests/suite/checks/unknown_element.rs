use super::kit::{assert_verdict, outcome};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardNoPhpError";
const ITEMS: &str = "$items = yield Workflow::executeActivity('items', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'array');";

#[test]
fn an_error_that_needs_an_element_is_possible() {
    let outcome = outcome("element-value", &format!("{ITEMS} foreach ($items as $item) {{ if ($item) {{ throw new \\TypeError('no'); }} }}"), CHECK);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["PHP raises TypeError: no", "the unknown condition at src/Flow.php:41 in run is true"]);
}

#[test]
fn an_error_of_a_list_that_is_not_empty_is_violated() {
    assert_verdict("element-count", &format!("{ITEMS} if ($items !== []) {{ throw new \\TypeError('no'); }}"), CHECK, Verdict::Violated);
}

#[test]
fn an_element_that_only_goes_to_an_activity_is_no_assumption() {
    let body = format!("{ITEMS} foreach ($items as $item) {{ Workflow::executeActivity('one', [$item]); }}");

    assert_verdict("element-given", &body, "StandardNoOpenOperationAtTheEnd", Verdict::Violated);
}

#[test]
fn an_operation_that_needs_another_element_is_possible() {
    let body = format!("{ITEMS} foreach ($items as $item) {{ if (is_string($item)) {{ yield Workflow::executeActivity('one', [$item]); }} }}");
    let outcome = outcome("element-other", &body, "StandardStarts_one");

    assert_eq!(outcome.verdict, Verdict::Possible);
}

#[test]
fn an_element_that_the_code_does_not_examine_leaves_the_answer_certain() {
    let body = format!(
        "{ITEMS} foreach ($items as $item) {{ Workflow::executeActivity('one', [$item]); }} yield Workflow::await(fn() => false); yield Workflow::timer(1); yield Workflow::executeActivity('two');"
    );

    assert_verdict("element-certain", &body, "StandardStarts_two", Verdict::Violated);
}
