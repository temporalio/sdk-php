use crate::engines::{checked, compare};
use crate::support::everystate::{Graph, Specification};
use crate::support::{assumed, options, project, replay};
use serde_json::{Value, json};
use twa::{Model, Project, Verdict};

fn check(name: &str, settings: Value, distinct: usize, paths: usize, assumptions: &[&str]) {
    let class = format!("App\\Messages\\{name}Workflow");
    let options = options(settings);
    let model = Model::convert(&Project::open(&project()).unwrap(), &class, &options).unwrap();
    let specification = Specification::new(&model);
    let report = specification.check();
    assert_eq!(report["status"], "ok", "{report}");

    let graph = specification.graph();
    let selected = Graph::paths(&graph);
    replay(&selected, &class, &options.arguments);

    assert_eq!(
        (&report["distinct"], selected.len(), assumed(&model.assumptions, &model.library_calls)),
        (&json!(distinct), paths, assumptions.iter().map(ToString::to_string).collect())
    );
}

#[test]
fn signal_that_waits_for_the_registration() {
    check("LateSignal", json!({ "signals": { "add": [[1]], "tick": [[]] }, "maxMessages": 2 }), 16, 8, &[]);
}

#[test]
fn registration_in_a_condition_of_a_helper_method() {
    let settings = json!({ "results": { "Shop.isOpen": [true, false] }, "signals": { "add": [[1]], "count": [[2]] }, "maxMessages": 2 });

    check("ConditionalHandler", settings, 109, 60, &[]);
}

#[test]
fn update_before_and_after_the_registration() {
    check("LateUpdate", json!({ "updates": { "set": [[2], [6]] }, "maxMessages": 2 }), 19, 13, &[]);
}

#[test]
fn registration_replaces_a_handler() {
    check("ReplacedHandler", json!({ "signals": { "go": [[]] }, "maxMessages": 2 }), 17, 6, &[]);
}

#[test]
fn handler_that_registers_a_handler() {
    check("NestedRegistration", json!({ "signals": { "open": [["o"]], "add": [["a"]] }, "maxMessages": 2 }), 18, 10, &[]);
}

#[test]
fn names_from_an_argument() {
    check("NamedHandlers", json!({ "arguments": [["a", "b"]], "signals": { "a": [[]], "b": [[]], "c": [[]] }, "maxMessages": 2 }), 8, 5, &[]);
}

#[test]
fn dynamic_signal_takes_the_names_without_a_handler() {
    check("DynamicSignal", json!({ "signals": { "stop": [[]], "add": [[3]], "other": [[4, "x"]] }, "maxMessages": 2 }), 126, 51, &[]);
}

#[test]
fn dynamic_update_with_a_validator() {
    check("DynamicUpdate", json!({ "updates": { "clear": [[9]], "add": [[3]], "other": [[4]] }, "maxMessages": 2 }), 11, 7, &[]);
}

#[test]
fn input_of_the_workflow_and_of_a_signal() {
    check("Input", json!({ "arguments": [2, "x"], "signals": { "add": [[1], [2]] }, "maxMessages": 2 }), 6, 3, &[]);
}

#[test]
fn whole_input_as_a_value() {
    let assumption =
        "The tool does not know the object of the input in WholeInputWorkflow.php:21. It takes the result as a value that the model does not know.";

    check("WholeInput", json!({ "arguments": [3] }), 3, 1, &[assumption]);
}

#[test]
fn input_without_the_value() {
    check("AbsentInput", json!({}), 3, 1, &[]);
}

#[test]
fn dynamic_workflow() {
    check("DynamicType", json!({ "arguments": ["a", 5] }), 3, 1, &[]);
}

#[test]
fn update_id_in_the_handlers() {
    check(
        "UpdateId",
        json!({ "signals": { "note": [[]] }, "updates": { "add": [[]] }, "maxMessages": 2 }),
        8,
        4,
        &[
            "The tool does not know the result of Workflow::getUpdateContext() in UpdateIdWorkflow.php:28. It takes the result as a value that the model does not know.",
            "The model did not run UpdateContext::getUpdateId() in UpdateIdWorkflow.php:28.",
        ],
    );
}

#[test]
fn messages_before_the_first_task() {
    let settings = json!({ "arguments": [5], "signals": { "add": [[1]], "late": [[2]] }, "updates": { "double": [[]] }, "maxMessages": 2, "batchSize": 3 });

    check("EarlyMessages", settings, 63, 67, &[]);
}

#[test]
fn handlers_of_a_parent_an_interface_and_a_trait() {
    let settings = json!({ "signals": { "add": [[1]], "tag": [["x"]] }, "updates": { "reset": [[7]] }, "maxMessages": 2 });

    check("InheritedHandlers", settings, 27, 13, &[]);
}

#[test]
fn abandoned_handlers_are_running_handlers_for_the_workflow() {
    check("AbandonedHandler", json!({ "signals": { "note": [[]], "close": [[]] }, "updates": { "save": [[]] }, "maxMessages": 2 }), 5, 3, &[]);
}

fn handlers_verdict(world: Value) -> Vec<(String, Verdict)> {
    let mut settings = world;
    settings["standard"] = json!(true);
    let verdicts = ["model", "run"].map(|engine| {
        let outcomes = checked("App\\Messages\\AbandonedHandlerWorkflow", &settings, engine).unwrap();
        outcomes.into_iter().find(|outcome| outcome.check == "StandardHandlersFinishAtTheEnd").map(|outcome| (engine.to_string(), outcome.verdict)).unwrap()
    });

    verdicts.to_vec()
}

#[test]
fn abandoned_handlers_are_not_reported() {
    let verdicts = handlers_verdict(json!({ "signals": { "note": [[]] }, "updates": { "save": [[]] }, "maxMessages": 2 }));

    assert_eq!(verdicts, [("model".into(), Verdict::Holds), ("run".into(), Verdict::Holds)]);
}

#[test]
fn other_handlers_are_reported_next_to_abandoned_handlers() {
    let verdicts = handlers_verdict(json!({ "signals": { "note": [[]], "close": [[]] }, "maxMessages": 2 }));

    assert_eq!(verdicts, [("model".into(), Verdict::Violated), ("run".into(), Verdict::Violated)]);
}

fn asked(query: &Value, value: &Value) -> Value {
    json!({ "reachable": { "equals": [{ "query": query }, { "value": value }] } })
}

#[test]
fn query_that_the_workflow_registers() {
    let total = json!({ "name": "total", "arguments": [5] });
    let rules = json!({ "First": asked(&total, &json!(16)), "Second": asked(&total, &json!(17)), "Changed": asked(&total, &json!(26)) });

    compare("App\\Messages\\LateQueryWorkflow", json!({ "rules": rules }), &[]);
}

#[test]
fn dynamic_query_takes_the_names_without_a_handler() {
    let other = json!({ "name": "other", "arguments": [1, "x"] });
    let rules = json!({ "Other": asked(&other, &json!("other2")), "Declared": asked(&json!("known"), &json!("declared")), "Absent": asked(&json!("known"), &json!("known0")) });

    compare("App\\Messages\\DynamicQueryWorkflow", json!({ "rules": rules }), &[]);
}

#[test]
fn type_error_of_a_dynamic_handler_fails_the_workflow() {
    check("DynamicTypeError", json!({ "signals": { "go": [[]] }, "updates": { "set": [[]] }, "maxMessages": 2 }), 5, 3, &[]);
}

#[test]
fn registration_before_the_first_messages_with_a_deferred_start() {
    let result = |total: i64| json!({ "reachable": { "equals": [{ "result": [] }, { "value": [10, total] }] } });
    let settings = json!({
        "arguments": [5],
        "signals": { "late": [[2]] },
        "maxMessages": 1,
        "batchSize": 2,
        "flags": { "workflowDeferredHandlerStart": true },
        "rules": { "Late": result(8), "NoSignal": result(10), "Never": result(12) }
    });

    compare("App\\Messages\\EarlyMessagesWorkflow", settings, &[]);
}

#[test]
fn handlers_and_a_query_share_a_variable_by_reference() {
    let world = json!({ "signals": { "add": [[3]], "drop": [[2]] }, "maxMessages": 2 });
    let rules =
        json!({ "Added": asked(&json!("shared"), &json!(6)), "Dropped": asked(&json!("shared"), &json!(-12)), "Copied": asked(&json!("sum"), &json!(6)) });
    let mut settings = world.clone();
    settings["rules"] = rules;

    check("SharedVariable", world, 8, 4, &[]);
    compare("App\\Messages\\SharedVariableWorkflow", settings, &[]);
}

fn unbound(file: &str, line: u32) -> String {
    format!(
        "The tool does not know the text of the error for a handler that PHP cannot bind to the workflow in {file}Workflow.php:{line}. It takes the result as a value that the model does not know."
    )
}

#[test]
fn method_of_another_object_as_a_handler() {
    let settings = json!({ "signals": { "cancel": [[2]] }, "updates": { "change": [[3]] }, "maxMessages": 2 });

    check("ForeignHandler", settings, 9, 5, &[&unbound("ForeignHandler", 40), &unbound("ForeignHandler", 41)]);
}

#[test]
fn method_of_a_parent_class_as_a_handler() {
    check("ParentMethod", json!({ "updates": { "add": [[3]] } }), 5, 2, &[&unbound("ParentMethod", 27)]);
}

#[test]
fn methods_of_another_object_as_dynamic_handlers() {
    let settings = json!({ "signals": { "a": [[2]] }, "updates": { "b": [[]] }, "maxMessages": 2 });

    check("ForeignDynamic", settings, 28, 15, &[]);
}

#[test]
fn dynamic_query_of_another_object() {
    let query = json!({ "name": "any", "arguments": [1] });
    let rules = json!({ "One": asked(&query, &json!(1)), "Two": asked(&query, &json!(2)), "Four": asked(&query, &json!(4)) });

    compare("App\\Messages\\ForeignDynamicWorkflow", json!({ "signals": { "a": [[2]] }, "updates": { "b": [[]] }, "maxMessages": 2, "rules": rules }), &[]);
}

#[test]
fn handlers_of_another_object_from_a_variable() {
    let settings = json!({ "signals": { "a": [[]] }, "updates": { "b": [[]], "close": [[3]] }, "maxMessages": 2 });

    check("HeldHandler", settings, 27, 13, &[&unbound("HeldHandler", 50)]);
}

#[test]
fn dynamic_handlers_with_private_members_of_a_parent_class() {
    check("InheritedDynamic", json!({ "signals": { "a": [[2]] }, "updates": { "b": [[3]] }, "maxMessages": 3 }), 31, 15, &[]);
}
