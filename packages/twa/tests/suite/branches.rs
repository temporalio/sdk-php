use crate::engines::checked;
use crate::rules::verdicts;
use crate::support::{options, project, specification};
use serde_json::{Value, json};
use std::process::Command;
use twa::{Model, Project, Verdict};

pub fn activities(class: &str, settings: Value) -> Vec<String> {
    let specification = specification(&format!("App\\Branches\\{class}"), &options(settings));
    let started = |command: &Value| (command["command"] == "ExecuteActivity").then(|| command["name"].as_str().unwrap().to_string());
    let mut runs: Vec<String> = specification
        .graph()
        .paths()
        .iter()
        .map(|path| {
            let commands = path.iter().flat_map(|state| &state.commands).flat_map(|frame| frame.as_array().unwrap());
            commands.filter_map(started).collect::<Vec<_>>().join(" ")
        })
        .collect();
    runs.sort();
    runs.dedup();

    runs
}

pub fn choices(class: &str, settings: Value) -> Vec<String> {
    let specification = specification(&format!("App\\Branches\\{class}"), &options(settings));
    let made = |event: &Value| (event["event"] == "choice").then(|| format!("{} is {}", event["condition"].as_str().unwrap(), event["answer"]));
    let graph = specification.graph();
    let mut runs: Vec<String> =
        graph.paths().iter().map(|path| path.iter().flat_map(|state| &state.batch).filter_map(made).collect::<Vec<_>>().join(", ")).collect();
    runs.sort();

    runs
}

pub fn check_both_answers(class: &str, condition: &str, line: u32) {
    check_both_answers_in(json!({}), class, condition, line);
}

pub fn check_both_answers_in(settings: Value, class: &str, condition: &str, line: u32) {
    assert_eq!(answers_at(settings, class, line), [format!("{condition} is false"), format!("{condition} is true")]);
}

pub fn answers_at(settings: Value, class: &str, line: u32) -> Vec<String> {
    let specification = specification(class, &options(settings));
    let graph = specification.graph();
    let paths = graph.paths();
    let events = paths.iter().flatten().flat_map(|state| &state.batch).filter(|event| event["event"] == "choice" && event["line"] == line);
    let mut answers: Vec<String> = events.map(|event| format!("{} is {}", event["condition"].as_str().unwrap(), event["answer"])).collect();
    answers.sort();
    answers.dedup();

    answers
}

fn operand(form: &str, known: bool) -> Vec<String> {
    choices("OperandWorkflow", json!({ "arguments": [form, known] }))
}

const HIGH_OR_LOW: [&str; 2] = ["$price > 1.5 is false", "$price > 1.5 is true"];

fn standard(class: &str, settings: Value) -> Vec<(String, Verdict)> {
    let mut settings = settings;
    settings["standard"] = json!(true);
    let outcomes = checked(&format!("App\\Branches\\{class}"), &settings, "model").unwrap();

    verdicts(&outcomes).into_iter().map(|(name, verdict, _, _)| (name.to_string(), verdict)).collect()
}

#[test]
fn unknown_float_starts_each_branch() {
    assert_eq!(activities("PriceWorkflow", json!({})), ["price refund", "price ship"]);
}

#[test]
fn unknown_float_keeps_the_check_that_the_workflow_finishes() {
    let verdicts = standard("PriceWorkflow", json!({}));

    assert!(verdicts.contains(&("StandardFinishes".into(), Verdict::Holds)));
}

#[test]
fn same_condition_on_unchanged_data_gives_one_answer() {
    assert_eq!(activities("SamePriceWorkflow", json!({})), ["price", "price refund ship"]);
}

#[test]
fn condition_after_an_assignment_gives_a_new_answer() {
    assert_eq!(activities("NewPriceWorkflow", json!({})), ["price price", "price price ship", "price refund price", "price refund price ship"]);
}

#[test]
fn condition_in_a_loop_on_unchanged_data_gives_one_answer() {
    assert_eq!(activities("RepeatedPriceWorkflow", json!({})), ["price", "price refund refund"]);
}

#[test]
fn assignment_after_the_condition_in_a_loop_gives_a_new_answer() {
    let runs = ["price price price", "price price refund price", "price refund price price", "price refund price refund price"];

    assert_eq!(activities("LaterPriceWorkflow", json!({})), runs);
}

const ANSWERS_AROUND_A_PAYMENT: [&str; 3] = ["", "refund", "refund refund"];
const ANSWERS_AROUND_AN_ORDER: [&str; 4] = ["order", "order refund", "refund order", "refund order refund"];

#[test]
fn same_condition_on_an_unchanged_property_gives_one_answer() {
    assert_eq!(activities("SameOrderWorkflow", json!({})), ["", "refund refund"]);
}

#[test]
fn write_to_the_property_gives_a_new_answer() {
    assert_eq!(activities("NewOrderWorkflow", json!({})), ANSWERS_AROUND_AN_ORDER);
}

#[test]
fn write_in_another_coroutine_gives_a_new_answer() {
    assert_eq!(activities("AsyncOrderWorkflow", json!({})), ANSWERS_AROUND_AN_ORDER);
}

#[test]
fn write_in_a_signal_handler_gives_a_new_answer() {
    let settings = json!({ "signals": { "replace": [[]] }, "maxMessages": 1 });

    assert_eq!(activities("SignalledOrderWorkflow", json!({})), ["label", "refund label refund"]);
    assert_eq!(activities("SignalledOrderWorkflow", settings), ["label", "label refund", "refund label", "refund label refund"]);
}

#[test]
fn write_to_the_property_gives_a_new_answer_to_a_condition_with_a_local_variable() {
    assert_eq!(activities("LimitedOrderWorkflow", json!({})), ANSWERS_AROUND_AN_ORDER);
}

#[test]
fn await_and_a_condition_on_the_same_property_give_one_answer() {
    assert_eq!(activities("AwaitedOrderWorkflow", json!({})), ["", "refund"]);
}

#[test]
fn answer_is_not_a_property_of_the_workflow() {
    let settings = json!({ "invariants": { "Fields": "DOMAIN Workflow = {\"order\"}" } });
    let outcomes = checked("App\\Branches\\SameOrderWorkflow", &settings, "model").unwrap();

    assert_eq!(outcomes[0].message, None);
    assert_eq!(outcomes[0].verdict, Verdict::Holds);
}

#[test]
fn method_that_changes_the_object_gives_a_new_answer() {
    assert_eq!(activities("DiscountedOrderWorkflow", json!({})), ["price", "price refund", "price refund refund"]);
}

#[test]
fn write_to_an_element_of_an_unknown_array_gives_a_new_answer() {
    assert_eq!(activities("ElementOrderWorkflow", json!({})), ["rows", "rows refund", "rows refund refund"]);
}

pub fn refusal(class: &str) -> String {
    let project = Project::open(&project()).unwrap();

    Model::convert(&project, &format!("App\\Branches\\{class}"), &options(json!({}))).err().unwrap().to_string()
}

#[test]
fn write_to_an_unknown_object_gives_a_new_answer() {
    assert_eq!(activities("PaidOrderWorkflow", json!({})), ANSWERS_AROUND_A_PAYMENT);
}

#[test]
fn write_to_an_unknown_object_through_another_variable_gives_a_new_answer() {
    assert_eq!(activities("AliasedOrderWorkflow", json!({})), ANSWERS_AROUND_A_PAYMENT);
}

#[test]
fn write_into_an_element_of_an_unknown_value_gives_a_new_answer() {
    assert_eq!(activities("KeyedOrderWorkflow", json!({})), ANSWERS_AROUND_A_PAYMENT);
}

#[test]
fn write_to_an_unknown_object_is_an_assumption() {
    let assumptions = assumptions("PaidOrderWorkflow");
    let own_object = "The model assumes that the object that the workflow changes in PaidOrderWorkflow.php:20 is not an object that the workflow made.";
    let no_error = "The tool does not know the object that the workflow changes in PaidOrderWorkflow.php:20. It assumes that the change raises no PHP error.";

    assert!(assumptions.contains(&own_object.into()), "{assumptions:?}");
    assert!(assumptions.contains(&no_error.into()), "{assumptions:?}");
}

#[test]
fn write_to_an_unknown_object_that_can_be_an_object_of_the_workflow_is_refused() {
    assert_eq!(refusal("RegisteredOrderWorkflow"), "Unsupported write to an object that can be an object of the workflow in RegisteredOrderWorkflow.php:20.");
}

#[test]
fn write_through_a_reference_parameter_gives_a_new_answer() {
    assert_eq!(activities("ReferencedOrderWorkflow", json!({})), ["rows", "rows refund", "rows refund refund"]);
}

#[test]
fn sort_of_an_unknown_array_gives_a_new_answer() {
    assert_eq!(activities("SortedOrderWorkflow", json!({})), ["rows", "rows refund", "rows refund refund"]);
}

#[test]
fn condition_in_a_then_callback_takes_both_branches() {
    let result = |value: &str| reachable(json!({ "equals": [{ "result": [] }, { "value": value }] }));

    assert_eq!(verdict("ThenWorkflow", &result("high")), Verdict::Possible);
    assert_eq!(verdict("ThenWorkflow", &result("low")), Verdict::Possible);
    assert_eq!(choices("ThenWorkflow", json!({})), ["$price > 99.5 is false", "$price > 99.5 is true"]);
}

#[test]
fn filter_takes_both_branches_for_each_item() {
    assert_eq!(activities("FilteredPricesWorkflow", json!({})), ["price price", "price price refund", "price price refund refund"]);
    assert_eq!(
        choices("FilteredPricesWorkflow", json!({})),
        [
            "$price > 99.5 is false, $price > 99.5 is false",
            "$price > 99.5 is false, $price > 99.5 is true",
            "$price > 99.5 is true, $price > 99.5 is false",
            "$price > 99.5 is true, $price > 99.5 is true"
        ]
    );
}

#[test]
fn filter_of_an_unknown_array_gives_an_unknown_array() {
    assert_eq!(choices("FilteredRowsWorkflow", json!({})), ["$rows is false", "$rows is true"]);
}

#[test]
fn filter_with_an_unknown_condition_in_an_await_condition_asks_for_the_whole_condition() {
    let condition = "array_filter($prices, fn(float $price) => $price > 99.5) !== []";
    let choices = choices("AwaitedPricesWorkflow", json!({}));

    assert_eq!(
        choices,
        [format!("{condition} is false, {condition} is false"), format!("{condition} is false, {condition} is true"), format!("{condition} is true"),]
    );
}

#[test]
fn map_takes_both_branches_for_each_item() {
    assert_eq!(activities("MappedPricesWorkflow", json!({})), ["price price refund", "price price ship"]);
    assert_eq!(choices("MappedPricesWorkflow", json!({})).len(), 4);
}

#[test]
fn map_of_an_unknown_array_gives_an_unknown_array() {
    assert_eq!(choices("MappedRowsWorkflow", json!({})), ["$names[0] === 'high' is false", "$names[0] === 'high' is true"]);
}

#[test]
fn sort_of_an_unknown_array_with_a_callback_gives_an_unknown_array() {
    assert_eq!(choices("SortedRowsWorkflow", json!({})), ["$rows[0]['paid'] is false", "$rows[0]['paid'] is true"]);
}

#[test]
fn sort_of_a_known_array_with_a_callback_gives_unknown_items() {
    assert_eq!(choices("SortedPricesWorkflow", json!({})), ["$prices[0] > 99.5 is false", "$prices[0] > 99.5 is true"]);
}

#[test]
fn result_of_then_in_a_variable_keeps_the_answer_of_its_callback() {
    assert_eq!(activities("ThenResultWorkflow", json!({})), ["price label", "price label ship"]);
}

#[test]
fn unknown_result_of_then_in_a_variable_makes_a_choice() {
    assert_eq!(choices("ThenPriceWorkflow", json!({})), ["$price > 99.5 is false", "$price > 99.5 is true"]);
}

#[test]
fn right_side_of_and_needs_a_true_left_side() {
    assert_eq!(operand("and", false), [""]);
    assert_eq!(operand("and", true), HIGH_OR_LOW);
}

#[test]
fn right_side_of_or_needs_a_false_left_side() {
    assert_eq!(operand("or", true), [""]);
    assert_eq!(operand("or", false), HIGH_OR_LOW);
}

#[test]
fn negation_makes_one_choice() {
    assert_eq!(operand("not", true), HIGH_OR_LOW);
}

#[test]
fn only_the_taken_side_of_a_ternary_makes_a_choice() {
    assert_eq!(operand("ternary", true), [""]);
    assert_eq!(operand("ternary", false), HIGH_OR_LOW);
}

#[test]
fn right_side_of_a_known_coalesce_needs_a_null_left_side() {
    assert_eq!(operand("coalesce", true), [""]);
    assert_eq!(operand("coalesce", false), HIGH_OR_LOW);
}

#[test]
fn coalesce_of_an_unknown_value_makes_a_choice() {
    assert_eq!(activities("CoalesceWorkflow", json!({})), ["discount label ship", "discount ship"]);
    assert_eq!(choices("CoalesceWorkflow", json!({})), ["$discount !== null is false", "$discount !== null is true"]);
}

#[test]
fn match_of_true_stops_at_the_first_true_arm() {
    assert_eq!(operand("match true", true), [""]);
    assert_eq!(operand("match true", false), HIGH_OR_LOW);
}

#[test]
fn match_of_an_unknown_value_makes_choices_in_the_order_of_the_arms() {
    let runs = [
        "$price === 1 is false, $price === 2 is false, $price === 3 is false",
        "$price === 1 is false, $price === 2 is false, $price === 3 is true",
        "$price === 1 is false, $price === 2 is true",
        "$price === 1 is true",
    ];

    assert_eq!(operand("match", true), runs);
}

#[test]
fn switch_of_an_unknown_value_makes_choices_in_the_order_of_the_cases() {
    let runs = ["$price == 1 is false, $price == 2 is false", "$price == 1 is false, $price == 2 is true", "$price == 1 is true"];

    assert_eq!(choices("SwitchWorkflow", json!({})), runs);
}

#[test]
fn isset_stops_at_the_first_absent_value() {
    let runs =
        ["isset($price->low) is false", "isset($price->low) is true, isset($price->high) is false", "isset($price->low) is true, isset($price->high) is true"];

    assert_eq!(operand("isset", true), runs);
}

#[test]
fn class_test_of_an_unknown_value_makes_a_choice() {
    assert_eq!(operand("instanceof", true), ["$price instanceof Countable is false", "$price instanceof Countable is true"]);
}

#[test]
fn empty_of_an_unknown_value_makes_a_choice() {
    assert_eq!(operand("empty", true), ["$price is false", "$price is true"]);
}

fn ships(class: &str) -> Vec<String> {
    activities(class, json!({}))
}

#[test]
fn while_loop_on_unchanged_data_ends_at_once_or_stops_at_the_bound() {
    assert_eq!(ships("WhileWorkflow"), ["price", "price ship ship"]);
}

#[test]
fn negated_loop_condition_on_unchanged_data_ends_at_once_or_stops_at_the_bound() {
    assert_eq!(ships("UntilWorkflow"), ["price", "price ship ship"]);
}

#[test]
fn for_loop_on_unknown_data_runs_zero_one_or_two_times() {
    assert_eq!(ships("ForWorkflow"), ["price", "price ship", "price ship ship"]);
}

#[test]
fn loop_with_a_known_limit_and_unchanged_data_stops_at_the_bound() {
    assert_eq!(ships("KnownLimitWorkflow"), ["price", "price ship ship"]);
}

#[test]
fn known_rounds_of_a_loop_do_not_count_for_the_bound() {
    assert_eq!(ships("KnownStartWorkflow"), ["price ship ship ship", "price ship ship ship ship ship"]);
}

#[test]
fn do_while_loop_on_unchanged_data_ends_after_one_round_or_stops_at_the_bound() {
    assert_eq!(ships("DoWhileWorkflow"), ["price ship", "price ship ship"]);
}

#[test]
fn loop_in_a_loop_counts_its_rounds_again() {
    assert_eq!(ships("NestedLoopWorkflow"), ["price label label", "price ship ship"]);
}

#[test]
fn foreach_over_an_unknown_array_runs_zero_one_or_two_times() {
    let runs = ["price", "price ship", "price ship label", "price ship label ship", "price ship label ship label", "price ship ship", "price ship ship label"];

    assert_eq!(ships("ForeachWorkflow"), runs);
}

#[test]
fn six_unknown_conditions_in_one_task_end_in_ten_seconds() {
    let start = std::time::Instant::now();
    let verdicts = standard("SixConditionsWorkflow", json!({}));

    assert!(verdicts.contains(&("StandardFinishes".into(), Verdict::Holds)));
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn endless_loop_without_a_yield_ends_with_an_answer() {
    let outcomes = checked("App\\Branches\\SpinWorkflow", &json!({ "standard": true }), "model").unwrap();

    assert_eq!(outcomes[0].verdict, Verdict::Error);
    assert_eq!(
        outcomes[0].message.as_deref(),
        Some(
            "The check StandardCanFinish of the rule StandardCanFinish stops with an error: One workflow task has more than 16 conditions on data that the model does not know. Make sure that each loop of the task has an end."
        )
    );
}

pub fn assumptions(class: &str) -> Vec<String> {
    checked(&format!("App\\Branches\\{class}"), &json!({ "standard": true }), "model").unwrap().remove(0).assumptions
}

#[test]
fn bound_of_a_loop_is_an_assumption() {
    let bound = "The model runs at most 2 rounds of the loop in WhileWorkflow.php:18 in which its condition uses a value that the model does not know.";

    assert_eq!(assumptions("WhileWorkflow")[1], bound);
}

#[test]
fn bound_of_a_foreach_is_an_assumption() {
    assert_eq!(
        assumptions("ForeachWorkflow")[0],
        "The model runs at most 2 rounds of the loop in ForeachWorkflow.php:18, because the model does not know the array."
    );
}

fn refunded() -> Value {
    json!({ "started": "refund" })
}

fn refunded_and_shipped() -> Value {
    json!({ "and": [{ "started": "refund" }, { "started": "ship" }] })
}

fn never(state: Value) -> Value {
    json!({ "failures": { "price": ["down"] }, "rules": { "Rule": { "never": state } } })
}

fn reachable(state: Value) -> Value {
    json!({ "failures": { "price": ["down"] }, "rules": { "Rule": { "reachable": state } } })
}

fn verdict(class: &str, settings: &Value) -> Verdict {
    checked(&format!("App\\Branches\\{class}"), settings, "model").unwrap()[0].verdict
}

#[test]
fn violation_in_one_branch_is_possible() {
    let outcomes = checked("App\\Branches\\PriceWorkflow", &never(refunded()), "model").unwrap();

    assert_eq!(outcomes[0].verdict, Verdict::Possible);
    assert!(!outcomes[0].passed);
    assert_eq!(
        outcomes[0].message.as_deref(),
        Some(
            "The rule Rule is violated. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18. Give the option \"results\": {\"price\": [<result>]}."
        )
    );
    assert_eq!(outcomes[0].trace.len(), 2);
    let choice = &outcomes[0].trace[1].events[1];
    assert_eq!(choice["event"], "choice");
    assert_eq!(choice["condition"], "$price > 99.5");
    assert_eq!(choice["file"], "workflows/Branches/PriceWorkflow.php");
    assert_eq!(choice["line"], 18);
    assert_eq!(choice["answer"], true);
}

#[test]
fn violation_that_a_run_without_a_choice_also_gives_is_violated() {
    let outcomes = checked("App\\Branches\\RefundWorkflow", &never(refunded()), "model").unwrap();
    let choices = outcomes[0].trace.iter().flat_map(|step| step.events.as_array().unwrap()).filter(|event| event["event"] == "choice").count();

    assert_eq!(outcomes[0].verdict, Verdict::Violated);
    assert_eq!(outcomes[0].message.as_deref(), Some("The rule Rule is violated."));
    assert_eq!(choices, 0);
}

#[test]
fn check_that_no_branch_violates_holds() {
    assert_eq!(verdict("PriceWorkflow", &never(refunded_and_shipped())), Verdict::Holds);
}

#[test]
fn state_in_one_branch_is_possible() {
    let outcomes = checked("App\\Branches\\PriceWorkflow", &reachable(refunded()), "model").unwrap();

    assert_eq!(outcomes[0].verdict, Verdict::Possible);
    assert_eq!(
        outcomes[0].message.as_deref(),
        Some(
            "A run gets to the state that the check Rule looks for. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18. Give the option \"results\": {\"price\": [<result>]}."
        )
    );
    assert_eq!(outcomes[0].trace.len(), 2);
}

#[test]
fn state_that_a_run_without_a_choice_also_has_is_reachable() {
    assert_eq!(verdict("RefundWorkflow", &reachable(refunded())), Verdict::Holds);
}

#[test]
fn state_that_no_branch_has_is_not_reachable() {
    assert_eq!(verdict("PriceWorkflow", &reachable(refunded_and_shipped())), Verdict::Violated);
}

#[test]
fn goal_in_one_branch_is_possible() {
    let settings = json!({ "rules": { "Rule": { "eventually": { "started": "refund" } } } });

    assert_eq!(verdict("PriceWorkflow", &settings), Verdict::Possible);
}

#[test]
fn step_rule_that_one_branch_breaks_is_possible() {
    let step = |state: Value| json!({ "rules": { "Rule": { "step": { "from": { "started": "price" }, "to": { "not": state } } } } });

    assert_eq!(verdict("PriceWorkflow", &step(refunded())), Verdict::Possible);
    assert_eq!(verdict("PriceWorkflow", &step(refunded_and_shipped())), Verdict::Holds);
}

#[test]
fn await_on_unchanged_data_gets_one_answer() {
    let runs = ["$approved is false", "$approved is true, $approved === true is false", "$approved is true, $approved === true is true"];

    let mut choices = choices("AwaitWorkflow", json!({}));
    choices.dedup();
    assert_eq!(choices, runs);
    assert_eq!(activities("AwaitWorkflow", json!({})), ["label", "label ship"]);
}

#[test]
fn await_with_a_known_part_makes_a_choice_only_when_the_unknown_part_decides() {
    let settings = json!({ "signals": { "approve": [[]], "prepare": [[]] }, "maxMessages": 2 });

    let mut choices = choices("ApprovalWorkflow", settings);
    choices.dedup();
    assert_eq!(choices, ["", "$this->approved is false", "$this->approved is true"]);
}

#[test]
fn end_after_an_unknown_await_is_possible() {
    let verdicts = standard("AwaitWorkflow", json!({}));

    assert!(verdicts.contains(&("StandardCanFinish".into(), Verdict::Possible)), "{verdicts:?}");
    assert!(verdicts.contains(&("StandardFinishes".into(), Verdict::Possible)), "{verdicts:?}");
}

#[test]
fn workflow_that_always_finishes_can_finish() {
    let verdicts = standard("PriceWorkflow", json!({}));

    assert!(verdicts.contains(&("StandardCanFinish".into(), Verdict::Holds)), "{verdicts:?}");
}

#[test]
fn workflow_that_always_finishes_before_the_bound_can_finish() {
    let verdicts = standard("PriceWorkflow", json!({ "maxOperations": 4 }));

    assert!(verdicts.contains(&("StandardCanFinish".into(), Verdict::Holds)), "{verdicts:?}");
}

#[test]
fn workflow_with_a_loop_that_stops_at_the_bound_possibly_finishes() {
    let verdicts = standard("WhileWorkflow", json!({}));

    assert!(verdicts.contains(&("StandardFinishes".into(), Verdict::Undetermined)), "{verdicts:?}");
    assert!(verdicts.contains(&("StandardCanFinish".into(), Verdict::Possible)), "{verdicts:?}");
}

#[test]
fn workflow_that_can_wait_for_a_signal_for_ever_possibly_finishes() {
    let verdicts = standard("HeldWorkflow", json!({ "signals": { "ping": [[]] }, "maxMessages": 1 }));

    assert!(verdicts.contains(&("StandardFinishes".into(), Verdict::Undetermined)), "{verdicts:?}");
    assert!(verdicts.contains(&("StandardCanFinish".into(), Verdict::Possible)), "{verdicts:?}");
}

#[test]
fn unknown_await_with_a_timeout_ends_in_both_ways() {
    let settings = json!({ "signals": { "approve": [[]] }, "maxMessages": 1 });

    assert_eq!(activities("TimedApprovalWorkflow", settings.clone()), ["refund", "ship"]);
    let verdicts = standard("TimedApprovalWorkflow", settings);
    assert!(verdicts.contains(&("StandardFinishes".into(), Verdict::Holds)), "{verdicts:?}");
}

#[test]
fn signal_handler_takes_both_branches() {
    let settings = json!({ "signals": { "approve": [[]] }, "maxMessages": 1 });

    assert_eq!(activities("HandlerWorkflow", settings), ["refund", "ship"]);
}

fn update_result(update: &str, result: &str) -> Verdict {
    let state = json!({ "equals": [{ "updateResults": { "name": update, "result": result } }, { "value": 1 }] });

    verdict("HandlerWorkflow", &json!({ "updates": { update: [[]] }, "maxMessages": 1, "rules": { "Rule": { "reachable": state } } }))
}

#[test]
fn update_handler_takes_both_branches() {
    assert_eq!(update_result("change", "approved"), Verdict::Possible);
    assert_eq!(update_result("change", "rejected"), Verdict::Possible);
}

#[test]
fn update_validator_takes_both_branches() {
    let settings = json!({ "updates": { "check": [[]] }, "maxMessages": 1 });

    assert_eq!(choices("HandlerWorkflow", settings), ["$approved is false", "$approved is true"]);
    assert_eq!(update_result("check", "checked"), Verdict::Possible);
}

#[test]
fn closure_takes_both_branches() {
    let result = |text: &str| reachable(json!({ "equals": [{ "result": [] }, { "value": text }] }));

    assert_eq!(verdict("ClosureWorkflow", &result("high")), Verdict::Possible);
    assert_eq!(verdict("ClosureWorkflow", &result("low")), Verdict::Possible);
}

fn query(name: &str, value: &str) -> twa::Outcome {
    let state = json!({ "and": [{ "status": "running" }, { "equals": [{ "query": name }, { "value": value }] }] });
    let settings = json!({ "signals": { "approve": [[]] }, "maxMessages": 1, "rules": { "Rule": { "reachable": state } } });

    checked("App\\Branches\\HandlerWorkflow", &settings, "model").unwrap().remove(0)
}

#[test]
fn query_with_the_same_answer_in_both_branches_is_known() {
    assert_eq!(query("kind", "order").verdict, Verdict::Holds);
}

#[test]
fn query_that_the_unknown_data_decides_is_unknown() {
    let outcome = query("state", "approved");

    assert_eq!(outcome.verdict, Verdict::Error);
    assert_eq!(outcome.message.as_deref(), Some("The rule Rule compares a value that the model does not know: {\"query\":\"state\"}."));
}

#[test]
fn rule_on_an_unknown_value_stops_with_an_error() {
    let state = json!({ "equals": [{ "property": ["approved"] }, { "value": true }] });
    let settings = json!({ "signals": { "approve": [[]] }, "maxMessages": 1, "rules": { "Rule": { "reachable": state } } });
    let outcome = checked("App\\Branches\\TimedApprovalWorkflow", &settings, "model").unwrap().remove(0);

    assert_eq!(outcome.verdict, Verdict::Error);
    assert_eq!(outcome.message.as_deref(), Some("The rule Rule compares a value that the model does not know: {\"property\":[\"approved\"]}."));
}

fn payload(value: &Value) -> Value {
    json!({ "payloads": [{ "metadata": { "encoding": "anNvbi9wbGFpbg==" }, "data": encoded(&value.to_string()) }] })
}

fn encoded(text: &str) -> String {
    const SYMBOLS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut symbols = String::new();
    for part in text.as_bytes().chunks(3) {
        let bits = part.iter().chain([&0, &0]).take(3).fold(0u32, |bits, byte| bits << 8 | u32::from(*byte));
        for index in 0..=part.len() {
            symbols.push(SYMBOLS[(bits >> (18 - 6 * index) & 63) as usize] as char);
        }
    }

    symbols
}

fn history(steps: &[(&str, Value)]) -> Value {
    let mut events = vec![];
    let mut add = |kind: &str, attributes: Value| {
        let id = (events.len() + 1).to_string();
        events.push(json!({ "eventId": id, "eventType": kind, "historyEventAttributes": attributes }));
        id
    };
    add("WORKFLOW_EXECUTION_STARTED", json!({ "originalExecutionRunId": "run" }));
    for (index, (activity, result)) in steps.iter().enumerate() {
        add("WORKFLOW_TASK_STARTED", json!({}));
        add("WORKFLOW_TASK_COMPLETED", json!({}));
        let scheduled = json!({ "activityId": (4 * index + 4).to_string(), "activityType": { "name": activity } });
        let scheduled = add("ACTIVITY_TASK_SCHEDULED", scheduled);
        add("ACTIVITY_TASK_COMPLETED", json!({ "scheduledEventId": scheduled, "result": payload(result) }));
    }
    add("WORKFLOW_TASK_STARTED", json!({}));
    add("WORKFLOW_TASK_COMPLETED", json!({}));
    add("WORKFLOW_EXECUTION_COMPLETED", json!({}));

    json!({ "events": events })
}

fn qualified(class: &str) -> String {
    if class.contains('\\') { class.into() } else { format!("App\\Branches\\{class}") }
}

pub fn conform(class: &str, world: Value, steps: &[(&str, Value)]) -> Value {
    let directory = twa::temp_directory("branches").unwrap();
    let report = twa::conform(&Project::open(&project()).unwrap(), &qualified(class), &options(world), &directory, &history(steps));
    std::fs::remove_dir_all(&directory).unwrap();

    report.unwrap()
}

#[test]
fn history_of_each_branch_conforms() {
    let conforms = json!({ "conforms": true, "tasks": 3 });

    assert_eq!(conform("PriceWorkflow", json!({}), &[("price", json!(120.5)), ("refund", Value::Null)]), conforms);
    assert_eq!(conform("PriceWorkflow", json!({}), &[("price", json!(20.5)), ("ship", Value::Null)]), conforms);
}

#[test]
fn history_that_no_branch_gives_does_not_conform() {
    let report = conform("PriceWorkflow", json!({}), &[("price", json!(120.5)), ("label", Value::Null)]);

    assert_eq!(report["conforms"], false);
    assert_eq!(report["task"], 2);
    assert_eq!(report["history"], json!(["ExecuteActivity label"]));
    assert_eq!(report["code"], json!([{ "command": "ExecuteActivity refund", "at": ["workflows/Branches/PriceWorkflow.php:19"] }]));
}

#[test]
fn history_with_different_answers_in_two_tasks_conforms() {
    let price = || ("price", json!(1));

    assert_eq!(conform("LaterPriceWorkflow", json!({}), &[price(), price(), ("refund", Value::Null), price()]), json!({ "conforms": true, "tasks": 5 }));
}

#[test]
fn history_that_changes_the_answer_on_unchanged_data_does_not_conform() {
    let report = conform("RepeatedPriceWorkflow", json!({}), &[("price", json!(1)), ("refund", Value::Null)]);

    assert_eq!(report["conforms"], false);
    assert_eq!(report["task"], 3);
}

pub fn compatible(old: &str, new: &str) -> Value {
    let directory = twa::temp_directory("branches").unwrap();
    let class = qualified;
    let report = twa::compatible(&Project::open(&project()).unwrap(), &class(old), &class(new), options(json!({})), &directory);
    std::fs::remove_dir_all(&directory).unwrap();

    report.unwrap()
}

#[test]
fn versions_with_the_same_commands_for_each_answer_are_compatible() {
    assert_eq!(compatible("PaidWorkflow", "PaidWorkflow")["compatible"], true);
}

#[test]
fn versions_that_differ_for_some_answers_are_undetermined() {
    let report = compatible("PaidWorkflow", "PriceWorkflow");

    assert_eq!(report["verdict"], "undetermined");
    assert_eq!(
        report["message"],
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PaidWorkflow.php:18, $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18. Give the option \"results\": {\"price\": [<result>]}."
    );
}

const EQUAL_DATA: &str =
    "The versions get equal data that the model does not know. The same condition text has the same answer in both versions of one workflow task.";

#[test]
fn workflow_is_compatible_with_itself() {
    let report = compatible("PriceWorkflow", "PriceWorkflow");

    assert_eq!(report["compatible"], true);
    assert_eq!(report["assumptions"], json!([EQUAL_DATA]));
}

#[test]
fn moved_lines_are_compatible() {
    let report = compatible("PriceWorkflow", "MovedPriceWorkflow");

    assert_eq!(report["compatible"], true);
    assert_eq!(report["assumptions"], json!([EQUAL_DATA]));
}

#[test]
fn versions_without_a_shared_condition_make_no_assumption() {
    let report = compatible("PaidWorkflow", "HigherPaidWorkflow");

    assert_eq!(report["compatible"], true);
    assert_eq!(report["assumptions"], Value::Null);
}

#[test]
fn swapped_branches_are_undetermined() {
    let report = compatible("PriceWorkflow", "SwappedPriceWorkflow");

    assert_eq!(report["verdict"], "undetermined");
    assert_eq!(
        report["message"],
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18, $price > 99.5 is true in workflows/Branches/SwappedPriceWorkflow.php:18. Give the option \"results\": {\"price\": [<result>]}."
    );
}

#[test]
fn changed_threshold_is_undetermined() {
    let report = compatible("PriceWorkflow", "HigherPriceWorkflow");

    assert_eq!(report["verdict"], "undetermined");
    assert_eq!(
        report["message"],
        "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18, $price > 100.5 is false in workflows/Branches/HigherPriceWorkflow.php:18. Give the option \"results\": {\"price\": [<result>]}."
    );
}

#[test]
fn versions_that_differ_before_a_choice_are_not_compatible() {
    let report = compatible("PriceWorkflow", "EarlyLabelWorkflow");

    assert_eq!(report["compatible"], false);
    assert_eq!(report["message"], "The new version sends other commands in the workflow task 1.");
}

fn twa(arguments: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).output().unwrap();

    (output.status.code(), String::from_utf8(output.stdout).unwrap())
}

#[test]
fn audit_names_a_possible_verdict_and_the_bound_of_a_loop() {
    let (code, report) = twa(&["audit", "tests/php/audit/branches", "target/audit-branches"]);
    let report: Value = serde_json::from_str(&report).unwrap();
    let class = &report["classes"][0];
    let sell = class["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardStarts_sell").unwrap();

    assert_eq!(code, Some(3));
    assert_eq!(sell["verdict"], "possible");
    assert_eq!(report["summary"]["possible"], 1);
    assert_eq!(class["uncovered"], json!(["more than 2 rounds of the loop in Selling.php:20"]));
}

#[test]
fn audit_text_names_a_possible_verdict_and_the_bound_of_a_loop() {
    let (code, text) = twa(&["audit", "--text", "tests/php/audit/branches", "target/audit-branches-text"]);

    assert_eq!(code, Some(3));
    assert_eq!(
        text,
        r#"Example\Branches\Selling   src/Selling.php
  World: start(); sell returns null or fails; price returns a value that the model does not know or fails
  Not covered: more than 2 rounds of the loop in Selling.php:20
  undetermined  StandardFinishes: The check StandardFinishes found no violation. The model does not run more than 2 rounds of the loop in Selling.php:20.
  undetermined  StandardNoOpenOperationAtTheEnd: The check StandardNoOpenOperationAtTheEnd found no violation. The model does not run more than 2 rounds of the loop in Selling.php:20.
  undetermined  StandardNoPhpError: The check StandardNoPhpError found no violation. The model does not run more than 2 rounds of the loop in Selling.php:20.
  undetermined  StandardHandlersFinishAtTheEnd: The check StandardHandlersFinishAtTheEnd found no violation. The model does not run more than 2 rounds of the loop in Selling.php:20.
  possible      StandardStarts_sell: A run gets to the state that the check StandardStarts_sell looks for. The run takes a branch on data that the model does not know: $price < 99.5 is false in src/Selling.php:20, $price > 199.5 is true in src/Selling.php:23. Give the option "arguments", "results", "signals" or "updates" that sets this data.
      1. start()
         -> ExecuteActivity price() at src/Selling.php:19 or src/Selling.php:21
      2. the result {"constant":"Opaque"} of price, $price < 99.5 is false in src/Selling.php:20, $price > 199.5 is true in src/Selling.php:23
         -> ExecuteActivity sell() at src/Selling.php:24
  2 checks hold
  assumption: The tool does not know the float 99.5 in Selling.php:20. It takes the result as a value that the model does not know.
  assumption: The model runs at most 2 rounds of the loop in Selling.php:20 in which its condition uses a value that the model does not know.
  assumption: The tool does not know the float 199.5 in Selling.php:23. It takes the result as a value that the model does not know.
  assumption: The tool has no value for the result of price in Selling.php:19. It takes the result as a value that the model does not know.

1 classes: 1 checked, 0 refused, 0 findings, 0 violated, 4 undetermined, 1 possible
"#
    );
}

fn tested(flags: &[&str], name: &str) -> (Option<i32>, String) {
    let directory = twa::temp_directory(name).unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    let rules = directory.join("PriceTest.php");
    std::fs::write(
        &rules,
        r#"<?php

declare(strict_types=1);

namespace App\Rules;

use App\Branches\PriceWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\World;

final class PriceTest
{
    public function testNoRefund(): void
    {
        World::of(PriceWorkflow::class)->assertNever(Activity::of('refund')->started());
    }
}
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("test").args(flags).arg(project()).arg(&rules).arg(directory.join("output")).output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    let text = String::from_utf8(output.stdout).unwrap().replace(&directory.display().to_string(), "<directory>");

    (output.status.code(), text.replace(&project().display().to_string(), "<project>"))
}

#[test]
fn rule_file_names_a_possible_verdict() {
    let (code, report) = tested(&[], "possible-json");
    let report: Value = serde_json::from_str(&report).unwrap();

    assert_eq!(code, Some(3));
    assert_eq!(report["tests"][0]["assertions"][0]["verdict"], "possible");
}

#[test]
fn rule_file_text_names_a_possible_verdict() {
    let (code, text) = tested(&["--text"], "possible-text");

    assert_eq!(code, Some(3));
    assert_eq!(
        text,
        r#"FAILED  App\Rules\PriceTest::testNoRefund
  <directory>/PriceTest.php:15
  possible      testNoRefund: The rule testNoRefund is violated. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18. Give the option "results": {"price": [<result>]}.
      In the last state of the trace: started(refund) = true
      1. start()
         -> ExecuteActivity price() at workflows/Branches/PriceWorkflow.php:17
      2. the result {"constant":"Opaque"} of price, $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18
         -> ExecuteActivity refund() at workflows/Branches/PriceWorkflow.php:19
  Repeat the check: twa check --text '<project>' 'App\Branches\PriceWorkflow' '<directory>/output/test-1' '<directory>/output/test-1.json'

1 tests: 0 passed, 1 failed, 0 errors
"#
    );
}

fn check(flags: &[&str]) -> (Option<i32>, String) {
    let directory = twa::temp_directory("possible-check").unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("options.json"), never(refunded()).to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.arg("check").args(flags).arg(project()).args(["App\\Branches\\PriceWorkflow"]).arg(directory.join("output")).arg(directory.join("options.json"));
    let output = command.output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    (output.status.code(), String::from_utf8(output.stdout).unwrap())
}

#[test]
fn check_exits_with_the_code_of_a_possible_verdict() {
    let (code, report) = check(&[]);

    assert_eq!(code, Some(3));
    assert_eq!(serde_json::from_str::<Value>(&report).unwrap()[0]["verdict"], "possible");
}

#[test]
fn check_text_names_a_possible_verdict() {
    let (code, text) = check(&["--text"]);

    assert_eq!(code, Some(3));
    assert_eq!(
        text,
        r#"App\Branches\PriceWorkflow
  possible      Rule: The rule Rule is violated. The run takes a branch on data that the model does not know: $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18. Give the option "results": {"price": [<result>]}.
      In the last state of the trace: started(refund) = true
      1. start()
         -> ExecuteActivity price() at workflows/Branches/PriceWorkflow.php:17
      2. the result {"constant":"Opaque"} of price, $price > 99.5 is true in workflows/Branches/PriceWorkflow.php:18
         -> ExecuteActivity refund() at workflows/Branches/PriceWorkflow.php:19

Assumptions:
  The tool does not know the float 99.5 in PriceWorkflow.php:18. It takes the result as a value that the model does not know.
  The tool has no value for the result of price in PriceWorkflow.php:17. It takes the result as a value that the model does not know.

1 checks: 0 hold, 0 violated, 0 undetermined, 0 vacuous, 0 errors, 1 possible
"#
    );
}

#[test]
fn model_without_an_unknown_condition_has_no_choice() {
    let model = twa::Model::convert(&Project::open(&project()).unwrap(), "App\\TripBookingWorkflow", &options(json!({ "standard": true }))).unwrap();
    let texts = ["\"choose\"", "Runtime!Guessing", "Runtime!Runs", "guessed"];

    assert_eq!(texts.map(|text| model.module.contains(text)), [false; 4]);
}

#[test]
fn endless_loop_with_an_unknown_break_stops_at_the_bound_of_the_operations() {
    assert_eq!(activities("PollWorkflow", json!({ "maxOperations": 3 })), ["price price", "price price price", "price price price price"]);
}

#[test]
fn unknown_value_beside_a_write_in_an_argument() {
    assert_eq!(activities("ChangedArgumentWorkflow", json!({ "failures": { "pay": ["declined"] } })), ["pay", "pay right"]);
}

fn known_state(form: &str) -> Vec<String> {
    activities("KnownStateWorkflow", json!({ "arguments": [form] }))
}

#[test]
fn known_value_in_the_state_gives_the_normal_answer() {
    assert_eq!(known_state("truth"), ["refund"]);
    assert_eq!(known_state("not"), ["ship"]);
    assert_eq!(known_state("identical"), ["ship"]);
    assert_eq!(known_state("not identical"), ["refund"]);
    assert_eq!(known_state("is_null"), ["ship"]);
    assert_eq!(known_state("isset"), ["refund"]);
    assert_eq!(known_state("empty"), ["ship"]);
}

#[test]
fn known_value_after_a_null_coalescing_operator_gives_the_normal_answer() {
    assert_eq!(known_state("coalesce"), ["refund"]);
    assert_eq!(known_state("coalesce identical"), ["ship"]);
    assert_eq!(activities("KnownCoalesceWorkflow", json!({})), ["label order"]);
}

#[test]
fn comparison_of_a_known_value_with_a_constant_gives_the_normal_answer() {
    assert_eq!(known_state("zero"), ["ship"]);
    assert_eq!(known_state("equal"), ["ship"]);
    assert_eq!(known_state("not equal"), ["ship"]);
    assert_eq!(known_state("more"), ["refund"]);
    assert_eq!(known_state("less"), ["ship"]);
    assert_eq!(known_state("more or equal"), ["ship"]);
    assert_eq!(known_state("text"), ["ship"]);
    assert_eq!(known_state("equal text"), ["refund"]);
    assert_eq!(known_state("equal null"), ["ship"]);
    assert_eq!(known_state("equal false"), ["refund"]);
}

#[test]
fn combination_of_known_values_gives_the_normal_answer() {
    assert_eq!(known_state("and"), ["ship"]);
    assert_eq!(known_state("or"), ["refund"]);
    assert_eq!(known_state("match"), ["refund"]);
    assert_eq!(activities("KnownSwitchWorkflow", json!({})), ["refund"]);
}

#[test]
fn known_value_after_an_unknown_value_does_not_use_the_remembered_answer() {
    assert_eq!(activities("ClearedOrderWorkflow", json!({})), ["", "refund", "refund ship", "ship"]);
}

#[test]
fn await_condition_asks_only_for_the_unknown_value() {
    assert_eq!(choices("KnownAwaitWorkflow", json!({})), [""]);
    let settings = json!({ "signals": { "prepare": [[]] }, "maxMessages": 1 });
    assert_eq!(choices("KnownAwaitWorkflow", settings), ["$this->ready is false", "$this->ready is true"]);
}

#[test]
fn loop_on_a_known_false_value_ends_without_a_choice() {
    assert_eq!(choices("KnownLoopWorkflow", json!({})), [""]);
}

fn null_test(form: &str) -> Vec<String> {
    activities("NullTestWorkflow", json!({ "arguments": [form] }))
}

#[test]
fn unknown_text_is_not_identical_to_null() {
    assert_eq!(null_test("identical"), ["price"]);
}

#[test]
fn unknown_text_is_different_from_null() {
    assert_eq!(null_test("different"), ["price"]);
}

#[test]
fn is_null_of_an_unknown_text_is_false() {
    assert_eq!(null_test("is_null"), ["price"]);
}

#[test]
fn unknown_text_wins_over_the_default_of_the_null_coalescing_operator() {
    assert_eq!(null_test("coalesce"), ["price"]);
}

#[test]
fn property_with_an_unknown_text_is_not_null() {
    assert_eq!(null_test("property"), ["price"]);
}

#[test]
fn signal_that_writes_null_changes_the_answer_after_a_yield() {
    let settings = json!({ "arguments": ["property"], "signals": { "drop": [[]] }, "maxMessages": 1 });

    assert_eq!(activities("NullTestWorkflow", settings), ["price", "price refund"]);
}

#[test]
fn element_that_an_array_can_lack_gives_both_answers() {
    assert_eq!(null_test("shifted"), ["price", "price refund"]);
}

#[test]
fn unknown_float_that_can_be_null_gives_both_answers() {
    assert_eq!(null_test("nullable"), ["price discount", "price discount refund"]);
}

#[test]
fn documented_type_does_not_exclude_null() {
    assert_eq!(null_test("documented"), ["price kind", "price kind refund"]);
}

#[test]
fn property_is_null_without_the_signal() {
    assert_eq!(activities("NullUntilSignalWorkflow", json!({})), [""]);
}

#[test]
fn signal_that_writes_an_unknown_text_ends_the_wait_for_null() {
    let settings = json!({ "signals": { "name": [[]] }, "maxMessages": 1 });

    assert_eq!(activities("NullUntilSignalWorkflow", settings), ["ship"]);
}

#[test]
fn queue_of_unknown_items_ends() {
    assert_eq!(activities("QueueWorkflow", json!({})), ["rows", "rows ship", "rows ship ship"]);
}

#[test]
fn stack_of_unknown_items_ends() {
    assert_eq!(activities("StackWorkflow", json!({})), ["rows", "rows ship", "rows ship ship"]);
}

#[test]
fn queue_of_unknown_batches_ends() {
    assert_eq!(activities("BatchWorkflow", json!({})), ["rows", "rows ship", "rows ship ship"]);
}

#[test]
fn item_that_goes_back_to_the_queue_gives_a_new_answer() {
    assert_eq!(
        activities("ReturnedQueueWorkflow", json!({})),
        ["rows", "rows ship", "rows ship label", "rows ship label ship", "rows ship label ship label", "rows ship ship", "rows ship ship label"]
    );
}

#[test]
fn queue_with_a_known_length_takes_each_item() {
    assert_eq!(activities("KnownCountQueueWorkflow", json!({})), ["price price price ship ship ship"]);
}

#[test]
fn loop_that_ends_at_a_break_on_unknown_data_runs_zero_one_or_two_times() {
    assert_eq!(activities("DrainedQueueWorkflow", json!({})), ["rows", "rows ship", "rows ship ship"]);
    assert_eq!(
        assumptions("DrainedQueueWorkflow")[0],
        "The model runs at most 2 rounds of the loop in DrainedQueueWorkflow.php:18 in which its condition uses a value that the model does not know."
    );
}

#[test]
fn queue_that_starts_with_a_round_runs_one_or_two_times() {
    assert_eq!(activities("FilledQueueWorkflow", json!({})), ["rows ship", "rows ship ship"]);
}

fn known_element(form: &str, other: u8) -> Vec<String> {
    activities("KnownElementWorkflow", json!({ "arguments": [form, other] }))
}

const ELEMENT_FORMS: [&str; 14] =
    ["index", "nested", "null", "appended", "less", "truth", "place", "property", "list", "count", "isset", "nested write", "foreach", "match"];

#[test]
fn true_comparison_of_a_known_element_beside_an_unknown_value_makes_no_choice() {
    assert_eq!(ELEMENT_FORMS.map(|form| (form, known_element(form, 1))), ELEMENT_FORMS.map(|form| (form, vec!["rows ship".to_string()])));
}

#[test]
fn false_comparison_of_a_known_element_beside_an_unknown_value_makes_no_choice() {
    assert_eq!(ELEMENT_FORMS.map(|form| (form, known_element(form, 2))), ELEMENT_FORMS.map(|form| (form, vec!["rows".to_string()])));
}

#[test]
fn comparison_of_an_unknown_element_makes_a_choice() {
    assert_eq!(["unknown", "unknown appended"].map(|form| known_element(form, 1)), [["rows", "rows ship"], ["rows", "rows ship"]]);
}

fn mixed_list(form: &str) -> Vec<String> {
    activities("MixedListWorkflow", json!({ "arguments": [form] }))
}

#[test]
fn handle_beside_an_unknown_value_is_not_null_for_sure() {
    assert_eq!(mixed_list("logger"), ["rows", "rows ship"]);
}

#[test]
fn next_key_after_unset_is_unknown_in_a_mixed_array() {
    assert_eq!(mixed_list("next key"), ["rows", "rows ship"]);
}

#[test]
fn write_with_an_unknown_key_makes_each_element_unknown() {
    assert_eq!(mixed_list("unknown key"), ["rows", "rows ship"]);
}

#[test]
fn comparison_of_a_whole_mixed_array_makes_a_choice() {
    assert_eq!(mixed_list("whole array"), ["rows", "rows ship"]);
}
