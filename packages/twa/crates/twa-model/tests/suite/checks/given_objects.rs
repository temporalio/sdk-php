use super::kit::verdict_of;
use crate::sdk::model::with_flow;
use twa_model::verdict::Verdict;

#[test]
fn a_workflow_gets_two_objects_that_can_be_null() {
    let flow = include_str!("../../php/greetings/Flow.php").replacen("run()", "run(?Box $first, ?Box $second)", 1).replacen(
        "BODY;",
        "foreach ([$first, $second] as $box) { if ($box !== null) { $box->count++; } } yield 1;",
        1,
    );
    let flow = format!("{flow}\nclass Box {{ public function __construct(public int $count) {{}} }}\n");
    let outcome = verdict_of("given-objects", &with_flow("given-objects", &flow), "StandardFinishes");

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn an_object_of_the_input_has_its_class() {
    let flow = include_str!("../../php/greetings/Flow.php").replacen("run()", "run(Box $box)", 1).replacen(
        "BODY;",
        "$held = null; foreach ([$box] as $item) { $held = $item; } if (!$held instanceof Box) { yield \\Temporal\\Workflow::await(fn() => false); }",
        1,
    );
    let flow = format!("{flow}\nclass Box {{ public function __construct(public int $count) {{}} }}\n");
    let outcome = verdict_of("class-of-input", &with_flow("class-of-input", &flow), "StandardFinishes");

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}

#[test]
fn an_enum_case_in_an_object_of_the_input_is_the_case() {
    let flow = include_str!("../../php/greetings/Flow.php").replacen("run()", "run(Order $order)", 1).replacen(
        "BODY;",
        "if ($order->kind === Kind::Second) { yield \\Temporal\\Workflow::executeActivity('pay'); } yield 1;",
        1,
    );
    let flow = format!(
        "{flow}\nenum Kind: string {{ case First = 'first'; case Second = 'second'; }}\nclass Order {{ public function __construct(public Kind $kind) {{}} }}\n"
    );
    let outcome = verdict_of("enum-of-input", &with_flow("enum-of-input", &flow), "StandardStarts_pay");

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}
