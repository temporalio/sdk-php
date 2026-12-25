use crate::support::everystate::{Graph, Specification};
use crate::support::{assumed, options, project, replay};
use serde_json::{Value, json};
use twa::{Model, Project};

pub fn check(class: &str, settings: Value, distinct: usize, paths: usize, assumptions: &[&str]) {
    let options = options(settings);
    let model = Model::convert(&Project::open(&project()).unwrap(), class, &options).unwrap();
    let specification = Specification::new(&model);
    let report = specification.check();
    assert_eq!(report["status"], "ok", "{report}");

    let graph = specification.graph();
    let selected = Graph::paths(&graph);
    replay(&selected, class, &options.arguments);

    assert_eq!(
        (&report["distinct"], selected.len(), assumed(&model.assumptions, &model.library_calls)),
        (&json!(distinct), paths, assumptions.iter().map(ToString::to_string).collect())
    );
}

fn results(names: &[&str]) -> Value {
    (1..).zip(names).map(|(value, name)| (name.to_string(), json!([value]))).collect::<serde_json::Map<_, _>>().into()
}

#[test]
fn map_with_keys_and_a_plain_value() {
    check("App\\Promises\\MapWorkflow", json!({ "results": results(&["a", "b"]), "failures": { "b": ["down"] } }), 8, 4, &[]);
}

#[test]
fn map_to_an_activity() {
    check("App\\Promises\\MapToActivityWorkflow", json!({ "results": results(&["a", "b", "next"]) }), 18, 6, &[]);
}

#[test]
fn map_with_a_callback_that_fails() {
    check("App\\Promises\\MapFailureWorkflow", json!({ "results": results(&["a", "b"]) }), 5, 2, &[]);
}

#[test]
fn reduce_with_the_index_and_the_total() {
    check("App\\Promises\\ReduceWorkflow", json!({ "results": results(&["a", "b"]), "failures": { "b": ["down"] } }), 9, 4, &[]);
}

#[test]
fn reduce_without_an_initial_value() {
    check("App\\Promises\\ReduceWithoutInitialWorkflow", json!({ "results": results(&["a", "b", "c"]) }), 7, 2, &[]);
}

#[test]
fn plain_values() {
    check("App\\Promises\\PlainValuesWorkflow", json!({ "results": results(&["a", "b"]) }), 3, 1, &[]);
}

#[test]
fn empty_lists() {
    check("App\\Promises\\EmptyListsWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn nested_combinators() {
    check("App\\Promises\\NestedWorkflow", json!({ "results": results(&["a", "b", "c"]) }), 36, 24, &[]);
}

#[test]
fn promise_in_resolve() {
    check("App\\Promises\\ResolvedPromiseWorkflow", json!({ "results": results(&["a"]) }), 6, 2, &[]);
}

#[test]
fn value_in_reject() {
    check("App\\Promises\\RejectedValueWorkflow", json!({}), 2, 1, &[]);
}

#[test]
fn callbacks_for_a_class_of_failures() {
    let settings = json!({ "results": results(&["a", "b"]), "failures": { "a": ["down"], "b": ["down"] } });

    check("App\\Promises\\CallbacksWorkflow", settings, 14, 8, &[]);
}

#[test]
fn callbacks_that_are_not_literals() {
    check("App\\Promises\\CallbackMethodsWorkflow", json!({ "results": results(&["a"]) }), 3, 1, &[]);
}

#[test]
fn finally_with_an_activity() {
    let settings = json!({ "results": results(&["a", "b", "c"]), "failures": { "a": ["down"], "b": ["down"] } });

    check("App\\Promises\\FinallyActivityWorkflow", settings, 12, 4, &[]);
}

#[test]
fn cancel_of_a_request() {
    check("App\\Promises\\CancelRequestWorkflow", json!({ "results": results(&["a"]) }), 6, 2, &[]);
}

#[test]
fn cancel_of_a_combinator_cancels_its_scopes() {
    for (kind, distinct, paths) in
        [("all", 6, 2), ("any", 6, 2), ("some", 6, 2), ("race", 5, 2), ("map", 6, 2), ("reduce", 7, 2), ("nested", 6, 2), ("await", 4, 1)]
    {
        check("App\\Promises\\CancelCombinedWorkflow", json!({ "arguments": [kind], "results": results(&["a"]) }), distinct, paths, &[]);
    }
}

#[test]
fn cancel_of_each_follower_cancels_the_combinator() {
    check("App\\Promises\\CancelFollowerWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn cancel_of_a_settled_combinator() {
    check("App\\Promises\\CancelSettledWorkflow", json!({}), 3, 1, &[]);
}
