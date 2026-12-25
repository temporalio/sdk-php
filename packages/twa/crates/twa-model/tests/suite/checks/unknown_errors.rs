use super::kit::{outcome, verdict_of};
use crate::sdk::model::with_flow;
use twa_model::verdict::Verdict;

const NO_PHP_ERROR: &str = "StandardNoPhpError";

fn flow(class: &str, body: &str) -> String {
    format!(
        "{}\nclass Lost extends {class} {{ public function __construct() {{ parent::__construct('lost'); }} }}\n",
        include_str!("../../php/greetings/Flow.php").replacen("BODY;", body, 1)
    )
}

#[test]
fn an_unknown_exception_can_be_a_php_error() {
    let body = "$lost = yield Workflow::executeActivity('greet'); if ($lost instanceof \\Throwable) { throw $lost; }";
    let outcome = outcome("unknown-throw", body, NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["No run of the model breaks the check. The check holds if the unknown exception that the code throws is not a PHP error."]);
}

#[test]
fn a_thrown_value_that_can_be_no_object_can_be_a_php_error() {
    let outcome = outcome("unknown-value-throw", "throw yield Workflow::executeActivity('greet');", NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Possible);
}

#[test]
fn an_exception_of_the_project_ends_the_run() {
    let outcome = verdict_of("project-exception", &with_flow("project-exception", &flow("\\RuntimeException", "yield 1; throw new Lost();")), NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn an_error_of_the_project_stops_the_run() {
    let outcome = verdict_of("project-error", &with_flow("project-error", &flow("\\Error", "yield 1; throw new Lost();")), NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Violated, "{outcome:?}");
}
