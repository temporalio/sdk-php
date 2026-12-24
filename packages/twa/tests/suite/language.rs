use crate::engines::checked;
use serde_json::{Value, json};
use twa::Verdict;

fn never_ships(class: &str, settings: Value, engine: &str) -> twa::Outcome {
    let mut settings = settings;
    settings["rules"] = json!({ "Rule": { "never": { "started": "ship" } } });

    checked(&format!("App\\Semantics\\{class}"), &settings, engine).unwrap().remove(0)
}

fn refusal(class: &str) -> String {
    checked(&format!("App\\Semantics\\{class}"), &json!({}), "model").err().unwrap().to_string()
}

fn check_unknown_order(class: &str, assumption: &str) {
    let model = never_ships(class, json!({}), "model");

    assert_eq!(never_ships(class, json!({}), "run").verdict, Verdict::Violated);
    assert_eq!(model.verdict, Verdict::Possible);
    assert_eq!(model.assumptions[0], assumption);
}

fn check_same_verdict(class: &str, settings: Value, verdict: Verdict) {
    assert_eq!(never_ships(class, settings.clone(), "run").verdict, verdict);
    assert_eq!(never_ships(class, settings, "model").verdict, verdict);
}

fn check_refused_sort(class: &str, line: u32) {
    assert_eq!(refusal(class), format!("Unsupported callback of usort() that can have an effect or throw an exception in {class}.php:{line}."));
}

fn check_refused_generator(class: &str, line: u32) {
    assert_eq!(refusal(class), format!("Unsupported generator that the workflow can use more than one time in {class}.php:{line}."));
}

#[test]
fn usort_gives_items_that_the_model_does_not_know() {
    check_unknown_order(
        "UnstableSortWorkflow",
        "The tool does not know the value that usort() gives in UnstableSortWorkflow.php:18. It takes the result as a value that the model does not know and assumes that the call raises no PHP error.",
    );
}

#[test]
fn uasort_gives_an_array_that_the_model_does_not_know() {
    check_unknown_order(
        "SortedStockWorkflow",
        "The tool does not know the value that uasort() gives in SortedStockWorkflow.php:18. It takes the result as a value that the model does not know and assumes that the call raises no PHP error.",
    );
}

#[test]
fn sort_of_texts_gives_an_array_that_the_model_does_not_know() {
    check_unknown_order(
        "SortedNamesWorkflow",
        "The tool does not know the value that sort() gives in SortedNamesWorkflow.php:18. It takes the result as a value that the model does not know and assumes that the call raises no PHP error.",
    );
}

#[test]
fn array_map_of_an_unknown_value_assumes_that_the_call_raises_no_error() {
    let assumptions = never_ships("CountedRowsWorkflow", json!({}), "model").assumptions;

    assert_eq!(
        assumptions[0],
        "The tool does not know the value of the argument $items of Twa\\Prelude::array_map() in CountedRowsWorkflow.php:22. It assumes that the value fits the type array and that the call raises no PHP error."
    );
}

#[test]
fn usort_with_a_callback_that_writes_a_property_is_refused() {
    check_refused_sort("CountedSortWorkflow", 20);
}

#[test]
fn usort_with_a_callback_that_writes_a_captured_variable_is_refused() {
    check_refused_sort("SharedSortCounterWorkflow", 19);
}

#[test]
fn usort_with_a_callback_that_throws_is_refused() {
    check_refused_sort("FailedSortWorkflow", 18);
}

#[test]
fn usort_with_a_callback_that_can_divide_by_zero_is_refused() {
    check_refused_sort("DividedSortWorkflow", 18);
}

#[test]
fn match_true_compares_an_int_with_identity() {
    check_same_verdict("StrictMatchWorkflow", json!({ "arguments": [5] }), Verdict::Violated);
}

#[test]
fn match_true_compares_a_text_with_identity() {
    check_same_verdict("StrictMatchWorkflow", json!({ "arguments": ["text"] }), Verdict::Violated);
}

#[test]
fn match_true_compares_an_array_with_identity() {
    check_same_verdict("StrictMatchWorkflow", json!({ "arguments": [[1]] }), Verdict::Violated);
}

#[test]
fn match_true_compares_true_with_identity() {
    check_same_verdict("StrictMatchWorkflow", json!({ "arguments": [true] }), Verdict::Holds);
}

#[test]
fn match_true_with_an_unknown_value_has_its_own_answer() {
    let results = json!({ "results": { "order": [5] } });

    assert_eq!(never_ships("StrictUnknownMatchWorkflow", results, "run").verdict, Verdict::Violated);
    assert_eq!(never_ships("StrictUnknownMatchWorkflow", json!({}), "model").verdict, Verdict::Possible);
}

#[test]
fn switch_true_with_an_int_is_refused() {
    assert_eq!(refusal("LooseSwitchWorkflow"), "Unsupported loose comparison in LooseSwitchWorkflow.php:19.");
}

#[test]
fn self_keeps_the_called_class() {
    check_same_verdict("LateStaticWorkflow", json!({ "arguments": ["self"] }), Verdict::Violated);
}

#[test]
fn parent_keeps_the_called_class() {
    check_same_verdict("LateStaticWorkflow", json!({ "arguments": ["parent"] }), Verdict::Violated);
}

#[test]
fn name_of_a_parent_keeps_the_class_of_the_object() {
    check_same_verdict("LateStaticWorkflow", json!({ "arguments": ["named parent"] }), Verdict::Violated);
}

#[test]
fn self_in_a_trait_keeps_the_called_class() {
    check_same_verdict("LateStaticWorkflow", json!({ "arguments": ["trait"] }), Verdict::Violated);
}

#[test]
fn callable_with_self_in_a_static_method_calls_the_named_class() {
    check_same_verdict("LateStaticWorkflow", json!({ "arguments": ["callable"] }), Verdict::Holds);
}

#[test]
fn callable_with_self_in_an_object_keeps_the_class_of_the_object() {
    check_same_verdict("LateStaticWorkflow", json!({ "arguments": ["callable of an object"] }), Verdict::Violated);
}

#[test]
fn private_static_method_of_another_class_is_refused() {
    assert_eq!(
        refusal("PrivateStaticMethodWorkflow"),
        "Unsupported use of the private method App\\Semantics\\FastCounter::step() in the class App\\Semantics\\Counter in PrivateStaticMethodWorkflow.php:14."
    );
}

#[test]
fn private_constant_of_another_class_is_refused() {
    assert_eq!(
        refusal("HiddenConstantWorkflow"),
        "Unsupported use of the private constant App\\Semantics\\WideGate::WIDTH in the class App\\Semantics\\Gate in HiddenConstantWorkflow.php:16."
    );
}

#[test]
fn private_property_of_a_parent_is_refused() {
    assert_eq!(
        refusal("PrivatePropertyWorkflow"),
        "Unsupported use of the private property App\\Semantics\\Purse::$coins in the class App\\Semantics\\LeatherPurse in PrivatePropertyWorkflow.php:19."
    );
}

#[test]
fn generator_that_two_yields_use_is_refused() {
    check_refused_generator("TwiceYieldedGeneratorWorkflow", 17);
}

#[test]
fn generator_in_a_branch_and_after_it_is_refused() {
    check_refused_generator("GeneratorAfterBranchWorkflow", 17);
}

#[test]
fn generator_that_a_loop_uses_is_refused() {
    check_refused_generator("GeneratorInLoopWorkflow", 17);
}

#[test]
fn generator_that_a_closure_uses_is_refused() {
    check_refused_generator("CapturedGeneratorWorkflow", 19);
}

#[test]
fn generator_that_two_variables_hold_is_refused() {
    check_refused_generator("CopiedGeneratorWorkflow", 17);
}

#[test]
fn generator_in_a_property_is_refused() {
    check_refused_generator("StoredGeneratorWorkflow", 20);
}

#[test]
fn generator_that_each_round_makes_runs_each_time() {
    check_same_verdict("GeneratorOfEachRoundWorkflow", json!({}), Verdict::Violated);
}
