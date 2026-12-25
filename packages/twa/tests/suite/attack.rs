use crate::branches::{compatible, conform};
use crate::engines::checked;
use crate::support::everystate::State;
use crate::support::{assumed, options, specification};
use serde_json::{Value, json};
use twa::{Outcome, Verdict};

fn outcome(class: &str, world: &Value, engine: &str) -> Outcome {
    checked(&format!("App\\Attack\\{class}"), world, engine).unwrap().remove(0)
}

fn world(state: Value) -> Value {
    json!({ "rules": { "Rule": { "never": state } } })
}

fn with(mut world: Value, option: &str, value: Value) -> Value {
    world[option] = value;
    world
}

fn check_missed_ship(class: &str, world: &Value, results: Value) {
    let real = outcome(class, &with(world.clone(), "results", results), "run").verdict;
    let model = outcome(class, world, "model").verdict;

    assert_eq!(real, Verdict::Violated);
    assert_eq!(model, Verdict::Possible);
}

fn never_ships() -> Value {
    world(json!({ "started": "ship" }))
}

#[test]
fn texts_that_differ_only_in_spaces_have_their_own_answers() {
    check_missed_ship("SpacedTextWorkflow", &never_ships(), json!({ "order": ["a  b"] }));
}

#[test]
fn history_of_a_text_with_two_spaces_conforms() {
    let report = conform("App\\Attack\\SpacedTextWorkflow", json!({}), &[("order", json!("a  b")), ("ship", Value::Null)]);

    assert_eq!(report, json!({ "conforms": true, "tasks": 3 }));
}

#[test]
fn switch_and_a_condition_with_another_precedence_have_their_own_answers() {
    check_missed_ship("PrecedenceWorkflow", &never_ships(), json!({ "order": [2] }));
}

#[test]
fn await_with_a_method_asks_again_after_a_write_in_the_same_task() {
    check_missed_ship("ChangedAwaitWorkflow", &never_ships(), json!({}));
}

#[test]
fn await_with_an_array_literal_asks_again_after_a_write_in_the_same_task() {
    check_missed_ship("ChangedListWorkflow", &never_ships(), json!({ "order": ["paid"] }));
}

#[test]
fn await_of_a_value_that_is_not_a_bool_resolves_after_the_first_test() {
    check_missed_ship("TruthyAwaitWorkflow", &never_ships(), json!({ "order": [5] }));
}

#[test]
fn method_that_changes_a_vendor_object_gives_a_new_answer() {
    check_missed_ship("CarbonWorkflow", &never_ships(), json!({}));
}

#[test]
fn signal_that_changes_a_vendor_object_gives_a_new_answer() {
    let world = with(with(never_ships(), "signals", json!({ "delay": [[]] })), "maxMessages", json!(1));

    check_missed_ship("CarbonSignalWorkflow", &world, json!({}));
}

#[test]
fn write_to_an_object_in_a_clone_gives_a_new_answer() {
    check_missed_ship("CloneWorkflow", &never_ships(), json!({ "price": [2.0] }));
}

#[test]
fn write_to_an_object_in_an_unknown_array_gives_a_new_answer() {
    check_missed_ship("ListedOrderWorkflow", &never_ships(), json!({ "price": [2.0] }));
}

#[test]
fn method_that_gives_a_random_number_gives_a_new_answer() {
    assert_eq!(outcome("DiceWorkflow", &never_ships(), "model").verdict, Verdict::Possible);
}

#[test]
fn known_rounds_leave_a_round_for_the_unknown_condition() {
    check_missed_ship("KnownRoundsWorkflow", &never_ships(), json!({ "order": [1] }));
}

fn check_named_error(class: &str, world: &Value, order: Value, assumptions: &[&str]) {
    let real = outcome(class, &with(world.clone(), "results", json!({ "order": [order] })), "run").verdict;
    let model = outcome(class, world, "model");

    assert_eq!(real, Verdict::Violated);
    assert_eq!(model.verdict, Verdict::Holds);
    assert_eq!(assumed(&model.assumptions, &model.library_calls), assumptions);
}

fn never_fails() -> Value {
    world(json!({ "status": "failed" }))
}

#[test]
fn arithmetic_on_an_unknown_value_names_the_type_error() {
    let assumption = "The tool does not know the operands of the operator + in SumWorkflow.php:20. It assumes that the operation raises no PHP error.";

    check_named_error("SumWorkflow", &json!({ "rules": { "Rule": { "reachable": { "status": "completed" } } } }), json!("abc"), &[assumption]);
}

#[test]
fn compound_and_unary_arithmetic_name_the_type_error() {
    let model = outcome("OrderSumWorkflow", &never_fails(), "model");

    assert_eq!(
        model.assumptions,
        [
            "The tool does not know the operands of the operator + in OrderSumWorkflow.php:19. It assumes that the operation raises no PHP error.",
            "The tool does not know the operands of the operator - in OrderSumWorkflow.php:21. It assumes that the operation raises no PHP error.",
        ]
    );
}

#[test]
fn arithmetic_on_numbers_makes_no_assumption_about_an_error() {
    let model = outcome("NumberSumWorkflow", &never_fails(), "model");

    assert_eq!(model.verdict, Verdict::Holds);
    assert_eq!(
        model.assumptions,
        ["The tool has no value for the result of price in NumberSumWorkflow.php:18. It takes the result as a value that the model does not know."]
    );
}

#[test]
fn date_of_an_unknown_text_names_the_exception() {
    let calls = [
        "The model did not run new DateTimeImmutable() in BadDateWorkflow.php:18.",
        "The model did not run DateTimeImmutable::format() in BadDateWorkflow.php:20.",
    ];

    check_named_error("BadDateWorkflow", &never_fails(), json!("bad"), &calls);
}

#[test]
fn interval_of_an_unknown_text_names_the_exception() {
    let assumption = "The model did not run new DateInterval() in BadIntervalWorkflow.php:18.";

    check_named_error("BadIntervalWorkflow", &never_fails(), json!("bad"), &[assumption]);
}

#[test]
fn library_method_with_an_unknown_operand_names_the_exception() {
    let calls = [
        "The model did not run new DateTimeImmutable() in BadModifyWorkflow.php:18.",
        "The model did not run DateTimeImmutable::modify() in BadModifyWorkflow.php:18.",
        "The model did not run DateTimeImmutable::format() in BadModifyWorkflow.php:20.",
    ];

    check_named_error("BadModifyWorkflow", &never_fails(), json!("bad bad"), &calls);
}

#[test]
fn static_library_method_with_an_unknown_operand_names_the_exception() {
    let calls = [
        "The model did not run CarbonImmutable::parse() in BadParseWorkflow.php:19.",
        "The model did not run CarbonImmutable::format() in BadParseWorkflow.php:21.",
    ];

    check_named_error("BadParseWorkflow", &never_fails(), json!("bad bad"), &calls);
}

#[test]
fn library_method_with_known_operands_is_in_the_list() {
    let model = outcome("KnownModifyWorkflow", &never_fails(), "model");

    assert_eq!(model.verdict, Verdict::Holds);
    assert_eq!(
        assumed(&model.assumptions, &model.library_calls),
        [
            "The model did not run new DateTimeImmutable() in KnownModifyWorkflow.php:19.",
            "The model did not run DateTimeImmutable::modify() in KnownModifyWorkflow.php:19.",
            "The model did not run DateTimeImmutable::format() in KnownModifyWorkflow.php:21.",
        ]
    );
}

#[test]
fn timer_of_an_unknown_duration_names_the_error() {
    let assumption = "The tool does not know the duration of the timer in UnknownTimerWorkflow.php:19. It assumes that the duration is not negative.";

    check_named_error("UnknownTimerWorkflow", &never_fails(), json!(-5), &[assumption]);
}

pub fn sent(class: &str, results: &Value) -> Vec<String> {
    let world = json!({ "results": results, "rules": { "Rule": { "never": { "status": "completed" } } } });
    let steps = checked(class, &world, "run").unwrap().remove(0).trace;
    let commands = steps.iter().flat_map(|step| step.commands.as_array().unwrap()).filter(|command| command["command"] == "ExecuteActivity");

    commands.map(|command| command["name"].as_str().unwrap().to_string()).collect()
}

fn check_different_data(old: &str, new: &str, results: Value, message: &str) {
    let (old, new) = (format!("App\\Attack\\{old}"), format!("App\\Attack\\{new}"));
    assert_ne!(sent(&old, &results), sent(&new, &results));

    let report = compatible(&old, &new);

    assert_eq!(report["verdict"], "undetermined");
    assert_eq!(report["message"], message);
}

fn high_price() -> Value {
    json!({ "price": [150.0] })
}

#[test]
fn versions_with_another_constant_are_undetermined() {
    check_different_data(
        "LimitWorkflow",
        "HigherLimitWorkflow",
        high_price(),
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > self::LIMIT is true in workflows/Attack/LimitWorkflow.php:21, $price > self::LIMIT is false in workflows/Attack/HigherLimitWorkflow.php:21. Give the option \"results\": {\"price\": [<result>]}.",
    );
}

#[test]
fn versions_with_another_value_of_a_variable_are_undetermined() {
    check_different_data(
        "VariableLimitWorkflow",
        "HigherVariableLimitWorkflow",
        high_price(),
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > $limit is true in workflows/Attack/VariableLimitWorkflow.php:20, $price > $limit is false in workflows/Attack/HigherVariableLimitWorkflow.php:20. Give the option \"results\": {\"price\": [<result>]}.",
    );
}

#[test]
fn versions_with_another_value_of_a_property_are_undetermined() {
    check_different_data(
        "PropertyLimitWorkflow",
        "HigherPropertyLimitWorkflow",
        high_price(),
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > $this->limit is true in workflows/Attack/PropertyLimitWorkflow.php:22, $price > $this->limit is false in workflows/Attack/HigherPropertyLimitWorkflow.php:22. Give the option \"results\": {\"price\": [<result>]}.",
    );
}

#[test]
fn versions_with_another_method_are_undetermined() {
    check_different_data(
        "MethodLimitWorkflow",
        "HigherMethodLimitWorkflow",
        high_price(),
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $this->isHigh($price) is true in workflows/Attack/MethodLimitWorkflow.php:24, $this->isHigh($price) is false in workflows/Attack/HigherMethodLimitWorkflow.php:24. Give the option \"results\": {\"price\": [<result>]}.",
    );
}

#[test]
fn versions_with_swapped_values_of_a_variable_are_undetermined() {
    let results = json!({ "rows": [[]], "price": [150.0] });

    check_different_data(
        "BranchLimitWorkflow",
        "SwappedBranchLimitWorkflow",
        results,
        "The new version sends other commands in the workflow task 3. The run takes a branch on data that the model does not know: $rows === [] is true in workflows/Attack/BranchLimitWorkflow.php:20, $price > $limit is true in workflows/Attack/BranchLimitWorkflow.php:25, $rows === [] is true in workflows/Attack/SwappedBranchLimitWorkflow.php:20, $price > $limit is false in workflows/Attack/SwappedBranchLimitWorkflow.php:25. Give the option \"results\": {\"rows\": [<result>]} and the option \"results\": {\"price\": [<result>]}.",
    );
}

#[test]
fn versions_that_test_the_result_of_another_call_are_undetermined() {
    let report = compatible("App\\Attack\\PricesWorkflow", "App\\Attack\\SwappedPricesWorkflow");

    assert_eq!(report["verdict"], "undetermined");
    assert_eq!(
        report["message"],
        "The new version sends other commands in the workflow task 3. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Attack/PricesWorkflow.php:20, $price > 99.5 is false in workflows/Attack/SwappedPricesWorkflow.php:20. Give the option \"results\": {\"price\": [<result>]}."
    );
}

#[test]
fn version_that_sends_no_command_for_some_answers_is_undetermined() {
    let message = "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Attack/ShippedPriceWorkflow.php:19, $price > 200.5 is false in workflows/Attack/HigherShippedPriceWorkflow.php:19. Give the option \"results\": {\"price\": [<result>]}.";

    check_different_data("ShippedPriceWorkflow", "HigherShippedPriceWorkflow", high_price(), message);
}

#[test]
fn version_with_the_same_definitions_is_compatible() {
    for class in ["LimitWorkflow", "VariableLimitWorkflow", "PropertyLimitWorkflow", "MethodLimitWorkflow", "BranchLimitWorkflow", "PricesWorkflow"] {
        let class = format!("App\\Attack\\{class}");

        assert_eq!(compatible(&class, &class)["compatible"], true, "{class}");
    }
}

#[test]
fn unset_of_an_element_of_an_unknown_array_gives_an_unknown_array() {
    let model = outcome("UnsetRowWorkflow", &never_fails(), "model");

    assert_eq!(model.verdict, Verdict::Holds);
    assert_eq!(
        model.assumptions,
        ["The tool has no value for the result of rows in UnsetRowWorkflow.php:18. It takes the result as a value that the model does not know."]
    );
}

#[test]
fn list_of_an_unknown_array_gives_unknown_values() {
    assert_eq!(outcome("SplitRowsWorkflow", &never_ships(), "model").verdict, Verdict::Possible);
}

#[test]
fn await_with_a_result_of_a_handler_ends_in_the_task_that_completes_the_update() {
    let settings = json!({ "updates": { "change": [[]] }, "maxMessages": 1 });
    let graph = specification("App\\Attack\\MeasuredAwaitWorkflow", &options(settings)).graph();
    let commands =
        |state: &State| state.commands.iter().flat_map(|frame| frame.as_array().unwrap()).map(|command| command["command"].clone()).collect::<Vec<_>>();
    let tasks: Vec<Vec<Value>> = graph.paths().iter().flatten().map(|state| commands(state)).collect();

    assert!(tasks.contains(&vec![json!("UpdateCompleted"), json!("CompleteWorkflow")]), "{tasks:?}");
}

#[test]
fn loop_on_a_remembered_answer_does_not_end() {
    let outcomes = checked("App\\Attack\\EndlessPriceWorkflow", &json!({ "standard": true }), "model").unwrap();
    let finishes = outcomes.iter().find(|outcome| outcome.check == "StandardFinishes").unwrap();

    assert_eq!(finishes.verdict, Verdict::Undetermined);
    assert_eq!(
        finishes.message.as_deref(),
        Some("The check StandardFinishes found no violation. The model does not run more than 2 rounds of the loop in EndlessPriceWorkflow.php:19.")
    );
}

#[test]
fn round_after_the_bound_leaves_a_rule_undetermined() {
    let third = json!({ "greater": [{ "calls": "label" }, { "value": 2 }] });
    let rules = json!({
        "Reached": { "reachable": third },
        "Never": { "never": third },
        "Leads": { "when": { "condition": third, "then": { "started": "price" } } },
    });
    let outcomes = checked("App\\Attack\\EndlessPriceWorkflow", &json!({ "rules": rules }), "model").unwrap();
    let verdict = |check: &str| outcomes.iter().find(|outcome| outcome.check == check).unwrap().verdict;

    assert_eq!(verdict("Reached"), Verdict::Undetermined);
    assert_eq!(verdict("Never"), Verdict::Undetermined);
    assert_eq!(verdict("Leads"), Verdict::Undetermined);
    assert_eq!(verdict("LeadsApplies"), Verdict::Undetermined);
}

#[test]
fn versions_that_differ_after_the_bound_of_the_rounds_are_undetermined() {
    let report = compatible("App\\Attack\\OldLoopWorkflow", "App\\Attack\\NewLoopWorkflow");

    assert_eq!(report["verdict"], "undetermined");
    assert_eq!(
        report["message"],
        "The search found no difference. The model does not run more than 2 rounds of the loop in OldLoopWorkflow.php:20 or more than 2 rounds of the loop in NewLoopWorkflow.php:20."
    );
}

#[test]
fn history_with_more_rounds_than_the_bound_is_undetermined() {
    let (high, ship) = (("price", json!(2.5)), ("ship", Value::Null));
    let round = [high.clone(), ship.clone()];
    let last = [("price", json!(1.0))];
    let two = conform("App\\Attack\\OldLoopWorkflow", json!({}), &[&round[..], &round[..], &last[..]].concat());
    let three = conform("App\\Attack\\OldLoopWorkflow", json!({}), &[&round[..], &round[..], &round[..], &last[..]].concat());

    assert_eq!(two, json!({ "conforms": true, "tasks": 6 }));
    assert_eq!(three["verdict"], "undetermined");
    assert_eq!(
        three["message"],
        "The history needs a round that the model does not run. The model does not run more than 2 rounds of the loop in OldLoopWorkflow.php:20."
    );
}

#[test]
fn bound_of_the_rounds_leaves_an_existence_check_undetermined() {
    let world = json!({ "rules": { "Rule": { "reachable": { "started": "ship" } } } });
    let outcome = outcome("ThirdRoundWorkflow", &world, "model");

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(
        outcome.message.unwrap(),
        "The state of the rule Rule is not reachable. The model does not run more than 2 rounds of the loop in ThirdRoundWorkflow.php:19."
    );
}

#[test]
fn bound_of_the_rounds_that_ends_no_loop_leaves_an_existence_check_violated() {
    let world = json!({ "rules": { "Rule": { "reachable": { "started": "ship" } } } });

    assert_eq!(outcome("ShortLoopWorkflow", &world, "model").verdict, Verdict::Violated);
}

#[test]
fn library_call_with_a_scalar_argument_gives_a_new_answer_to_a_condition_on_a_library_object() {
    assert_eq!(outcome("LibraryCartWorkflow", &never_ships(), "model").verdict, Verdict::Possible);
}
