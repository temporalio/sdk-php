use super::kit::{assert_verdict, outcome};
use twa_model::verdict::Verdict;

const START: &str = "StandardStarts_pay";
const PAY: &str = "yield Workflow::executeActivity('pay');";

fn body(result: &str, condition: &str, then: &str) -> String {
    format!("$x = yield Workflow::executeActivity('get', [], ActivityOptions::new()->withStartToCloseTimeout(5), '{result}'); if ({condition}) {{ {then} }}")
}

#[test]
fn a_start_after_a_remainder_is_possible() {
    assert_verdict("examined-remainder", &body("int", "$x % 7 === 3", PAY), START, Verdict::Possible);
}

#[test]
fn a_start_after_a_key_of_a_result_is_possible() {
    assert_verdict("examined-key", &body("array", "isset($x['id'])", PAY), START, Verdict::Possible);
}

#[test]
fn a_start_after_a_large_count_is_undetermined() {
    let outcome = outcome("examined-count", &body("array", "count($x) > 5", PAY), START);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(
        outcome.reasons,
        [
            "No run of the model gets to the state that the check looks for. The model has only some values of the data: the result of get can have a different number of elements."
        ]
    );
}

#[test]
fn an_error_after_the_type_of_an_element_is_possible() {
    let error = "throw new \\TypeError('no');";

    assert_verdict("examined-element", &body("array", "is_string($x[0] ?? null)", error), "StandardNoPhpError", Verdict::Possible);
}

#[test]
fn an_error_after_a_count_is_violated() {
    let error = "throw new \\TypeError('no');";

    assert_verdict("examined-error", &body("array", "count($x) > 0", error), "StandardNoPhpError", Verdict::Violated);
}
