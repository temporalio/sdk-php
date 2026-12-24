use crate::branches::{answers_at, check_both_answers};
use crate::engines::checked;
use crate::support::everystate::State;
use crate::support::{options, project, replay, specification};
use serde_json::{Value, json};
use twa::{Model, Project, Verdict};

fn results_of(class: &str, settings: Value) -> Vec<String> {
    let class = format!("App\\Real\\{class}");
    let options = options(settings);
    let specification = specification(&class, &options);
    let graph = specification.graph();
    let paths = graph.paths();
    replay(&paths, &class, &options.arguments);

    let end = |state: &State| {
        state.commands.iter().flat_map(|frame| frame.as_array().unwrap()).rfind(|command| command["command"] != "Ack").unwrap()["result"].to_string()
    };
    let mut ends: Vec<String> = paths.iter().map(|path| end(path.last().unwrap())).collect();
    ends.sort();
    ends.dedup();

    ends
}

fn reports_of(class: &str, settings: Value) -> Vec<Vec<String>> {
    let class = format!("App\\Real\\{class}");
    let options = options(settings);
    let specification = specification(&class, &options);
    let graph = specification.graph();
    let paths = graph.paths();
    replay(&paths, &class, &options.arguments);

    let is_report = |command: &&Value| command["command"] == "ExecuteActivity" && command["name"] == "report";
    let text = |command: &Value| command["args"][0].as_str().unwrap_or_default().to_string();
    let reports = |path: &Vec<&State>| {
        let commands = path.iter().flat_map(|state| &state.commands).flat_map(|frame| frame.as_array().unwrap());
        commands.filter(is_report).map(text).collect()
    };

    paths.iter().map(reports).collect()
}

fn refusal(class: &str) -> String {
    let project = Project::open(&project()).unwrap();

    Model::convert(&project, &format!("App\\Real\\{class}"), &options(json!({}))).err().unwrap().to_string()
}

fn down() -> Value {
    json!({ "failures": { "deploy": ["down"] } })
}

#[test]
fn private_helper_of_a_parent_gives_the_class_of_the_stub() {
    assert_eq!(results_of("HiddenHelpersWorkflow", json!({ "arguments": [false] })), ["\"orders\""]);
}

#[test]
fn private_helper_of_a_parent_in_the_options_has_an_effect() {
    let outcomes = checked("App\\Real\\HiddenHelpersWorkflow", &json!({ "arguments": [true], "standard": true }), "model").unwrap();
    let starts = outcomes.into_iter().find(|outcome| outcome.check == "StandardStarts_order").unwrap();

    assert_eq!(starts.verdict, Verdict::Possible);
}

#[test]
fn tested_class_gives_the_method_of_a_package() {
    assert_eq!(results_of("TimeoutWorkflow", down()), ["\"done\""]);
}

#[test]
fn right_side_of_and_knows_the_tested_class() {
    assert_eq!(results_of("IdleTimeoutWorkflow", down()), ["\"done\""]);
}

#[test]
fn code_after_an_early_return_knows_the_tested_class() {
    assert_eq!(results_of("EarlyReturnWorkflow", down()), ["\"done\"", "\"failed\""]);
}

#[test]
fn caught_class_gives_the_method_of_a_package() {
    assert_eq!(results_of("CaughtClassWorkflow", down()), ["\"done\"", "\"failed\""]);
}

#[test]
fn method_of_a_tested_exception_gives_both_answers() {
    check_both_answers("App\\Real\\RefusedOrderWorkflow", "$failure->status() === 402", 19);
}

#[test]
fn property_of_a_tested_exception_gives_both_answers() {
    check_both_answers("App\\Real\\RefusedStatusWorkflow", "$failure->status === 402", 19);
}

#[test]
fn method_of_a_tested_result_gives_both_answers() {
    let answers = answers_at(json!({}), "App\\Real\\TestedResultWorkflow", 18);

    assert_eq!(answers[2..], ["$order->isPaid() is false", "$order->isPaid() is true"]);
}

#[test]
fn assignment_ends_the_tested_class() {
    let reason = "Unsupported method isIdleTimeout() of the type throwable in OtherVariableWorkflow.php:23.";

    assert_eq!(refusal("OtherVariableWorkflow"), reason);
}

#[test]
fn result_that_gives_its_own_argument_has_a_type() {
    let results = json!({ "batch": [{ "processed": 1, "isLast": false }, { "processed": 1, "isLast": true }] });

    assert_eq!(results_of("BatchWorkflow", json!({ "results": results, "failures": { "batch": ["down"] } })), ["0", "1", "2"]);
}

#[test]
fn yield_from_a_closure_parameter_runs_the_closure() {
    assert_eq!(results_of("GuardedStepWorkflow", down()), ["\"deploy\"", "\"failed\""]);
}

#[test]
fn closure_that_goes_through_two_methods_runs() {
    assert_eq!(results_of("NestedStepWorkflow", down()), ["\"deploy\"", "\"failed\""]);
}

#[test]
fn yield_from_a_method_reference_runs_the_method() {
    assert_eq!(results_of("ReferencedStepWorkflow", down()), ["\"deploy\"", "\"failed\""]);
}

#[test]
fn instanceof_with_a_listed_class_name_gives_the_answer_of_php() {
    let answers =
        |cause: bool, root: bool| format!(r#"[{{"value":false,"key":0}},{{"value":true,"key":1}},{{"value":{cause},"key":2}},{{"value":{root},"key":3}}]"#);

    assert_eq!(
        results_of("ListedClassWorkflow", down()),
        [answers(false, false), answers(false, true), answers(true, false), answers(true, true), "null".into()]
    );
}

#[test]
fn is_string_of_an_unknown_value_gives_both_answers() {
    check_both_answers("App\\Real\\TextResultWorkflow", "is_string($order)", 18);
}

#[test]
fn array_merge_of_an_unpacked_list_gives_an_array() {
    check_both_answers("App\\Real\\ReducedListWorkflow", "count($names) > 1", 21);
}

#[test]
fn array_filter_with_a_reference_to_a_function_keeps_the_texts() {
    let settings = json!({ "results": { "names": [["a", 2]] } });

    assert_eq!(reports_of("TextNamesWorkflow", settings), [["a"]]);
}

#[test]
fn array_filter_with_a_reference_to_a_method_keeps_the_accepted_values() {
    assert_eq!(reports_of("OwnFilterWorkflow", json!({})), [["order 1", "order 3"]]);
}

#[test]
fn own_method_calls_a_reference_to_a_function() {
    assert_eq!(reports_of("ListedTextsWorkflow", json!({})), [["a"]]);
}

#[test]
fn promise_of_a_step_is_not_a_generator() {
    assert_eq!(results_of("StepOutcomeWorkflow", json!({ "results": { "deploy": ["up"] } })), ["\"up\""]);
}

#[test]
fn continue_as_new_of_an_own_method_gives_no_value() {
    assert_eq!(results_of("ContinuedBatchWorkflow", json!({ "arguments": [2] })), ["null"]);
}

#[test]
fn enum_that_can_be_null_gives_its_value_after_a_null_check() {
    let settings = json!({ "arguments": [{ "escalation": "reject" }] });

    assert_eq!(reports_of("EscalationWorkflow", settings), [["reject"]]);
}

fn verdict_of(class: &str, settings: Value, check: &str) -> (Verdict, Option<String>) {
    engine_verdict_of(class, settings, check, "model")
}

fn engine_verdict_of(class: &str, settings: Value, check: &str, engine: &str) -> (Verdict, Option<String>) {
    let mut settings = settings;
    settings["standard"] = true.into();
    let outcomes = checked(&format!("App\\Real\\{class}"), &settings, engine).unwrap();
    let outcome = outcomes.into_iter().find(|outcome| outcome.check == check).unwrap();

    (outcome.verdict, outcome.message)
}

fn failed_deploy_with_a_cancel() -> Value {
    json!({ "failures": { "deploy": ["down"] }, "updates": { "cancel": [[]] }, "maxMessages": 1 })
}

const OPEN_AT_THE_END: &str = "StandardNoOpenOperationAtTheEnd";

#[test]
fn failure_path_that_does_not_wait_for_an_update_leaves_its_operation_open() {
    let (verdict, _) = verdict_of("OpenUpdateWorkflow", failed_deploy_with_a_cancel(), OPEN_AT_THE_END);

    assert_eq!(verdict, Verdict::Violated);
}

#[test]
fn failure_path_that_does_not_wait_for_an_update_ends_with_a_running_handler() {
    let (verdict, _) = verdict_of("OpenUpdateWorkflow", failed_deploy_with_a_cancel(), "StandardHandlersFinishAtTheEnd");

    assert_eq!(verdict, Verdict::Violated);
}

#[test]
fn failure_path_that_waits_for_an_update_has_no_open_operation() {
    let (verdict, _) = verdict_of("AwaitedUpdateWorkflow", failed_deploy_with_a_cancel(), OPEN_AT_THE_END);

    assert_eq!(verdict, Verdict::Holds);
}

#[test]
fn failure_path_that_waits_for_an_update_has_no_running_handler() {
    let (verdict, _) = verdict_of("AwaitedUpdateWorkflow", failed_deploy_with_a_cancel(), "StandardHandlersFinishAtTheEnd");

    assert_eq!(verdict, Verdict::Holds);
}

#[test]
fn filter_of_a_property_without_a_default_value_reads_a_captured_variable() {
    assert_eq!(results_of("LateNodesWorkflow", json!({ "arguments": ["x"] })), ["[{\"value\":\"a\",\"key\":0}]"]);
}

fn error_after_a_refused_start(engine: &str) {
    let settings = json!({ "arguments": [false], "signals": { "open": [[]] }, "batchSize": 2, "standard": true });
    let outcomes = checked("App\\Real\\RefusedStartWorkflow", &settings, engine).unwrap();
    let outcome = outcomes.into_iter().find(|outcome| outcome.check == "StandardNoPhpError").unwrap();
    let error = "PHP error = Error: Typed property App\\Real\\RefusedStartWorkflow::$lock must not be accessed before initialization at workflows/Real/RefusedStartWorkflow.php:38";

    assert_eq!((outcome.verdict, outcome.values), (Verdict::Violated, vec!["status = failed".to_string(), error.to_string()]));
}

#[test]
fn handler_of_a_refused_start_reads_a_property_that_has_no_value() {
    error_after_a_refused_start("model");
}

#[test]
fn handler_of_a_refused_start_reads_a_property_that_has_no_value_in_the_run_engine() {
    error_after_a_refused_start("run");
}

#[test]
fn abandoned_child_that_started_is_not_an_open_operation() {
    let (verdict, _) = verdict_of("DetachedChildWorkflow", json!({}), OPEN_AT_THE_END);

    assert_eq!(verdict, Verdict::Holds);
}

#[test]
fn abandoned_child_that_started_is_not_an_open_operation_in_the_run_engine() {
    let (verdict, _) = engine_verdict_of("DetachedChildWorkflow", json!({ "results": { "scan": [null] } }), OPEN_AT_THE_END, "run");

    assert_eq!(verdict, Verdict::Holds);
}

#[test]
fn abandoned_child_that_did_not_start_is_an_open_operation() {
    let (verdict, _) = verdict_of("UnstartedChildWorkflow", json!({}), OPEN_AT_THE_END);

    assert_eq!(verdict, Verdict::Violated);
}

#[test]
fn child_that_the_parent_terminates_is_an_open_operation() {
    let (verdict, _) = verdict_of("TerminatedChildWorkflow", json!({}), OPEN_AT_THE_END);

    assert_eq!(verdict, Verdict::Violated);
}

#[test]
fn abandoned_child_gives_the_commands_of_the_sdk() {
    assert_eq!(results_of("DetachedChildWorkflow", json!({ "results": { "scan": ["ok"] } })), ["null"]);
}

#[test]
fn is_int_of_a_number_gives_true() {
    assert_eq!(results_of("MixedTypeTestWorkflow", json!({ "arguments": [true] })), ["true"]);
}

#[test]
fn is_int_of_a_text_gives_false() {
    assert_eq!(results_of("MixedTypeTestWorkflow", json!({ "arguments": [false] })), ["false"]);
}

#[test]
fn endless_loop_names_the_start_that_gives_it() {
    let settings = json!({ "arguments": { "one": [1, 1], "none": [1, 0] }, "maxOperations": 4 });
    let message = "The check StandardFinishes found no violation before the bound maxOperations = 4 stopped a run. The run begins with start(1, 0). Give a larger maxOperations.";

    assert_eq!(verdict_of("ImportedRowsWorkflow", settings, "StandardFinishes"), (Verdict::Undetermined, Some(message.into())));
}

#[test]
fn element_of_an_unknown_documented_list_has_the_documented_class() {
    let model = Model::convert(&Project::open(&project()).unwrap(), "App\\Real\\ShippedCratesWorkflow", &options(json!({}))).unwrap();
    let text = "The tool takes each element of the array in ShippedCratesWorkflow.php:18 as an object of the class App\\Real\\Crate, because the doc comment of the property gives this class. This needs a data converter of the project, because the JSON converter of the SDK gives an array.";

    assert!(model.assumptions.contains(&text.to_string()));
}

#[test]
fn list_with_one_of_two_documented_classes_has_elements_of_no_known_class() {
    check_both_answers("App\\Real\\CratesOrBoxesWorkflow", "is_bool($item->isHeavy)", 20);
}

#[test]
fn list_in_a_documented_list_has_texts() {
    assert_eq!(reports_of("GroupedNamesWorkflow", json!({ "results": { "plan": [{ "groups": [["a", "b"], ["c"]] }] } })), [["a", "b", "c"]]);
}

#[test]
fn child_workflow_with_an_unknown_name_is_some_operation() {
    let model = Model::convert(&Project::open(&project()).unwrap(), "App\\Real\\NamedChildWorkflow", &options(json!({}))).unwrap();
    let text = "The tool does not know the name of the operation in NamedChildWorkflow.php:18. It takes the name as one that is different from each name that the tool knows.";

    assert!(model.assumptions.contains(&text.to_string()));
}
