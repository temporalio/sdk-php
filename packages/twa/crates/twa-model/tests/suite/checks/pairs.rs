use super::kit::outcome;
use twa_model::verdict::Verdict;

#[test]
fn an_operation_of_a_second_round_needs_the_integer_2() {
    let guests = "$guests = yield Workflow::newChildWorkflowStub(Ceremony::class)->hold('a');";
    let body = format!("{guests} $all = []; for ($i = 0; $i < $guests; $i++) {{ $all[] = Workflow::executeActivity('greet'); }} yield $all[0] ?? 1;");
    let outcome = outcome("pairs-round", &body, "StandardNoOpenOperationAtTheEnd");

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, ["The run needs a list with two elements or the integer 2 in an input."]);
}
