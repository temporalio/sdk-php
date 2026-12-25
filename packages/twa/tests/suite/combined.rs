use crate::attack::sent;
use crate::branches::{activities, assumptions, choices, compatible};
use serde_json::json;

fn answers(class: &str, form: &str) -> Vec<String> {
    choices(class, json!({ "arguments": [form, 3] }))
}

fn both(condition: &str) -> Vec<String> {
    ["false", "true"].map(|answer| format!("{condition} is {answer}")).to_vec()
}

#[test]
fn nullsafe_call_and_a_condition_on_the_same_value_ask_two_questions() {
    assert_eq!(
        choices("NullsafeOrderWorkflow", json!({})),
        [
            "$order === null is false, $order is false",
            "$order === null is false, $order is true",
            "$order === null is true, $order is false",
            "$order === null is true, $order is true"
        ]
    );
}

#[test]
fn replay_value_that_decides_a_branch_is_false_in_a_first_run() {
    assert_eq!(activities("ReplayedValueWorkflow", json!({})), ["price"]);
    assert_eq!(
        assumptions("ReplayedValueWorkflow"),
        [
            "The model takes Workflow::isReplaying() in ReplayedValueWorkflow.php:18 as false. The check does not see a replay. A branch on this value can break a replay.",
            "The tool has no value for the result of price in ReplayedValueWorkflow.php:19. It takes the result as a value that the model does not know."
        ]
    );
}

#[test]
fn value_that_a_parameter_by_reference_changes_gets_a_new_answer() {
    assert_eq!(activities("ReplacedPriceWorkflow", json!({})), ["price price", "price price refund", "price price refund ship", "price price ship"]);
}

#[test]
fn filter_callback_with_an_unknown_result_takes_both_branches_for_each_item() {
    let runs = [("false", "false"), ("false", "true"), ("true", "false"), ("true", "true")];

    assert_eq!(choices("PaidRowsWorkflow", json!({})), runs.map(|(first, second)| format!("$row['paid'] is {first}, $row['paid'] is {second}")));
}

#[test]
fn filter_without_a_callback_takes_both_branches_for_an_unknown_item() {
    assert_eq!(choices("GivenPricesWorkflow", json!({})), both("array_filter([yield $shop->price()])"));
}

#[test]
fn map_that_starts_activities_for_an_unknown_array_runs_zero_one_or_two_times() {
    assert_eq!(activities("RefundedRowsWorkflow", json!({})), ["rows", "rows refund", "rows refund refund"]);
    assert_eq!(
        assumptions("RefundedRowsWorkflow"),
        [
            "The tool does not know the value of the argument $row of App\\Branches\\RefundedRowsWorkflow::() in RefundedRowsWorkflow.php:19. It assumes that the value fits the type array.",
            "The model runs at most 2 rounds of the loop in RefundedRowsWorkflow.php:19, because the model does not know the array.",
            "The tool has no value for the result of rows in RefundedRowsWorkflow.php:18. It takes the result as a value that the model does not know."
        ]
    );
}

#[test]
fn sort_by_key_with_a_callback_gives_an_unknown_array() {
    assert_eq!(choices("SortedKeysWorkflow", json!({})), both("$names['a'] > 1"));
}

#[test]
fn unknown_static_property_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "static property"), both("self::$visits > 2"));
}

#[test]
fn unknown_static_variable_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "static variable"), both("$count > 2"));
}

#[test]
fn unknown_sum_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "sum"), both("array_sum([$price, 1]) > 2"));
}

#[test]
fn unknown_arithmetic_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "arithmetic"), both("$price * 2 - 1 > 2"));
}

#[test]
fn unknown_float_cast_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "float cast"), both("(float) $limit > $price"));
}

#[test]
fn unknown_integer_cast_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "int cast"), both("(int) $price === 2"));
}

#[test]
fn unknown_sprintf_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "sprintf"), both("sprintf('%.2f', $price) === '1.00'"));
}

#[test]
fn unknown_spaceship_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "spaceship"), both("($price <=> 1.5) === 1"));
}

#[test]
fn unknown_exclusive_or_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "exclusive or"), both("$price xor true"));
}

#[test]
fn last_element_of_an_unknown_array_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "last element"), both("end($rows)"));
}

#[test]
fn unknown_reduced_value_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "reduced"), both("array_reduce($rows, static fn($sum, $row) => $sum + 1, 0) > 2"));
}

#[test]
fn unknown_short_ternary_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "short ternary"), both("$price"));
}

#[test]
fn sprintf_with_an_unknown_format_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "unknown format"), both("sprintf(self::WORDS[$price][0], $form) === 'Salut, Ann'"));
}

#[test]
fn unknown_context_value_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "context"), both("Workflow::getLastCompletionResult() === 'paid'"));
}

#[test]
fn unknown_pattern_result_takes_both_branches() {
    assert_eq!(answers("ConstructWorkflow", "pattern"), both("preg_match('/a/', sprintf('%.2f', $price)) === 1"));
}

#[test]
fn await_on_an_unknown_static_property_takes_both_branches() {
    assert_eq!(
        answers("AwaitedConstructWorkflow", "static property"),
        ["self::$visits > 2 is false, self::$visits > 2 is false", "self::$visits > 2 is false, self::$visits > 2 is true", "self::$visits > 2 is true"]
    );
}

#[test]
fn await_on_unknown_arithmetic_takes_both_branches() {
    assert_eq!(answers("AwaitedConstructWorkflow", "arithmetic"), both("$prices[0] * 2 > 2"));
}

#[test]
fn await_on_an_unknown_exclusive_or_takes_both_branches() {
    assert_eq!(answers("AwaitedConstructWorkflow", "exclusive or"), both("$prices[0] xor true"));
}

#[test]
fn await_on_a_map_with_a_known_result_makes_no_choice() {
    assert_eq!(answers("AwaitedConstructWorkflow", "mapped"), [""]);
}

#[test]
fn remainder_and_bits_of_an_unknown_value_name_the_type_error() {
    assert_eq!(
        assumptions("RemainderWorkflow"),
        [
            "The tool does not know the operands of the operator % in RemainderWorkflow.php:19. It assumes that the operation raises no PHP error.",
            "The tool does not know the operands of the operator | in RemainderWorkflow.php:19. It assumes that the operation raises no PHP error."
        ]
    );
}

fn check_different_data(name: &str) {
    let (old, new) = (format!("App\\Combined\\{name}Workflow"), format!("App\\Combined\\Higher{name}Workflow"));
    let results = json!({ "price": [150.0] });

    assert_eq!(sent(&old, &results), ["price", "refund"]);
    assert_eq!(sent(&new, &results), ["price", "ship"]);
    assert_eq!(compatible(&old, &new)["verdict"], "undetermined");
}

#[test]
fn versions_with_another_value_of_a_static_property_are_undetermined() {
    check_different_data("StaticLimit");
}

#[test]
fn versions_with_another_value_of_a_changed_static_property_are_undetermined() {
    check_different_data("ChangedStatic");
}

#[test]
fn versions_with_another_value_of_a_static_variable_are_undetermined() {
    check_different_data("StaticVariable");
}

#[test]
fn versions_with_another_callback_of_a_map_are_undetermined() {
    check_different_data("MappedLimit");
}

#[test]
fn versions_with_another_constant_in_a_callback_are_undetermined() {
    check_different_data("FilteredLimit");
}

#[test]
fn versions_with_another_item_of_a_filtered_array_are_undetermined() {
    check_different_data("FilteredPrice");
}

#[test]
fn versions_with_another_callback_in_a_variable_are_undetermined() {
    check_different_data("HeldCallback");
}

#[test]
fn versions_with_another_item_of_a_sorted_array_are_undetermined() {
    check_different_data("SortedPrice");
}

#[test]
fn versions_with_another_capture_of_a_reduce_callback_are_undetermined() {
    check_different_data("ReducedPrice");
}

fn check_different_field(name: &str) {
    let (old, new) = (format!("App\\Combined\\{name}Workflow"), format!("App\\Combined\\Other{name}Workflow"));
    let results = json!({ "order": [[[1], []]] });

    assert_ne!(sent(&old, &results), sent(&new, &results));
    assert_eq!(compatible(&old, &new)["verdict"], "undetermined");
}

#[test]
fn versions_that_map_another_unknown_array_are_undetermined() {
    check_different_field("LabelledRows");
}

#[test]
fn versions_with_another_unknown_result_of_a_callback_are_undetermined() {
    check_different_field("PaidField");
}

#[test]
fn versions_with_another_namespace_constant_are_undetermined() {
    check_different_data("GlobalLimit");
}

#[test]
fn versions_with_another_defined_constant_are_undetermined() {
    check_different_data("DefinedLimit");
}

#[test]
fn versions_with_another_argument_of_a_nested_method_are_undetermined() {
    check_different_data("PolicyLimit");
}

#[test]
fn version_with_the_same_callback_is_compatible() {
    for name in [
        "StaticLimit",
        "MappedLimit",
        "FilteredLimit",
        "FilteredPrice",
        "HeldCallback",
        "SortedPrice",
        "ReducedPrice",
        "GlobalLimit",
        "DefinedLimit",
        "PolicyLimit",
    ] {
        let class = format!("App\\Combined\\{name}Workflow");

        assert_eq!(compatible(&class, &class)["compatible"], true, "{class}");
    }
}

#[test]
fn unknown_input_with_a_type_can_be_null() {
    assert_eq!(activities("NullInputWorkflow", json!({})), ["", "absent"]);
}
