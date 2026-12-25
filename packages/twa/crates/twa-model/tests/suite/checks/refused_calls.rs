use super::kit::{outcome, verdict_of};
use crate::sdk::model::with_flow;
use twa_model::verdict::Verdict;

const NO_PHP_ERROR: &str = "StandardNoPhpError";
const METHOD: &str = "    #[WorkflowMethod]";

fn started(parameter: &str) -> String {
    let constructor = format!("    #[Workflow\\WorkflowInit]\n    public function __construct({parameter}) {{}}\n\n{METHOD}");

    include_str!("../../php/greetings/Flow.php").replacen("BODY;", "yield 1;", 1).replacen(METHOD, &constructor, 1)
}

#[test]
fn a_call_without_a_needed_argument_is_an_error() {
    let outcome = outcome("refused-argument", "yield 1; (static fn(int $number) => $number)();", NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Violated, "{outcome:?}");
}

#[test]
fn a_call_without_a_needed_argument_is_a_type_error() {
    let body = "yield 1; try { (static fn(int $number) => $number)(); } catch (\\TypeError) { }";
    let outcome = outcome("refused-caught", body, NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn a_constructor_with_more_arguments_than_the_workflow_method_gets_them_without_a_type() {
    let outcome = verdict_of("refused-start", &with_flow("refused-start", &started("CarbonInterval $interval")), NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, ["PHP raises TypeError at the start of run"]);
}

#[test]
fn a_constructor_with_a_number_that_the_workflow_method_does_not_have_gets_it() {
    let outcome = verdict_of("given-start", &with_flow("given-start", &started("int $number")), NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn an_argument_with_a_wrong_type_is_a_type_error() {
    let outcome = outcome("refused-type", "yield 1; try { (static fn(array $numbers) => $numbers)(1); } catch (\\TypeError) { }", NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn a_stub_in_a_field_with_the_type_of_the_activity_is_a_type_error() {
    let field = "    private Greeter $greeter;\n\n    #[WorkflowMethod]";
    let flow = include_str!("../../php/greetings/Flow.php")
        .replacen("BODY;", "$this->greeter = Workflow::newActivityStub(Greeter::class); yield $this->greeter->greet('name');", 1)
        .replacen(METHOD, field, 1);
    let outcome = verdict_of("refused-field", &with_flow("refused-field", &flow), NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, ["PHP raises TypeError at src/Flow.php:43 in run"]);
}
