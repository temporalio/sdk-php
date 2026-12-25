use crate::promises::check;
use crate::rules::{outcomes, verdicts};
use serde_json::json;
use twa::Verdict;

#[test]
fn details_that_the_run_sets() {
    check("App\\State\\CurrentDetailsWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn unknown_details() {
    check("App\\State\\UnknownDetailsWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn memo_that_the_run_changes() {
    let assumptions = [
        "The tool does not know the value of step at the start of the run in MemoWorkflow.php:20. It takes the result as a value that the model does not know.",
        "The tool does not know the operands of the operator + in MemoWorkflow.php:21. It assumes that the operation raises no PHP error.",
        "The tool does not know the value of step at the start of the run in MemoWorkflow.php:23. It takes the result as a value that the model does not know.",
        "The tool does not know the value of old at the start of the run in MemoWorkflow.php:23. It takes the result as a value that the model does not know.",
    ];
    check("App\\State\\MemoWorkflow", json!({}), 3, 1, &assumptions);
}

#[test]
fn search_attributes_that_the_run_changes() {
    for (count, distinct, paths) in [(0, 3, 1), (1, 3, 1)] {
        let assumptions = [
            "The tool does not know the value of status at the start of the run in SearchAttributesWorkflow.php:24. It takes the result as a value that the model does not know.",
            "The tool does not know the value of count at the start of the run in SearchAttributesWorkflow.php:24. It takes the result as a value that the model does not know.",
        ];
        check("App\\State\\SearchAttributesWorkflow", json!({ "arguments": [count] }), distinct, paths, &assumptions);
    }
}

#[test]
fn upsert_of_a_list_that_can_be_empty() {
    for (status, distinct, paths) in [(json!(null), 3, 1), (json!("started"), 3, 1)] {
        check("App\\State\\NoSearchAttributesWorkflow", json!({ "arguments": [status] }), distinct, paths, &[]);
    }
}

#[test]
fn typed_search_attributes_that_the_run_changes() {
    let assumptions = [
        "The tool does not know the value of status at the start of the run in TypedAttributesWorkflow.php:21. It takes the result as a value that the model does not know.",
        "The tool does not know the value of status at the start of the run in TypedAttributesWorkflow.php:26. It takes the result as a value that the model does not know.",
        "The tool does not know the value of count at the start of the run in TypedAttributesWorkflow.php:27. It takes the result as a value that the model does not know.",
    ];
    check("App\\State\\TypedAttributesWorkflow", json!({}), 3, 1, &assumptions);
}

#[test]
fn execution_of_an_external_workflow() {
    let assumptions = ["The tool assumes that the external workflow in ExternalExecutionWorkflow.php:20 exists and is open."];
    check("App\\State\\ExternalExecutionWorkflow", json!({}), 3, 1, &assumptions);
}

#[test]
fn execution_of_a_child_workflow() {
    let rule = json!({ "reachable": { "equals": [{ "result": [] }, { "value": ["Child", "child"] }] } });
    let outcomes = outcomes("App\\State\\ChildExecutionWorkflow", json!({ "rules": { "KnownIds": rule } }));

    assert_eq!(verdicts(&outcomes), [("KnownIds", Verdict::Holds, true, None)]);
}

#[test]
fn type_of_the_run() {
    check("App\\State\\NextOfTheSameTypeWorkflow", json!({}), 3, 1, &[]);
}

#[test]
fn options_of_a_stub() {
    let assumptions =
        ["The tool does not know the options of the stub in StubOptionsWorkflow.php:20. It takes the result as a value that the model does not know."];
    check("App\\State\\StubOptionsWorkflow", json!({}), 3, 1, &assumptions);
}

#[test]
fn each_field_of_the_info() {
    let outcomes = outcomes("App\\State\\InfoFieldsWorkflow", json!({ "rules": { "Fails": { "never": { "status": "failed" } } } }));

    assert_eq!(verdicts(&outcomes), [("Fails", Verdict::Holds, true, None)]);
}

#[test]
fn same_answer_at_each_read_of_a_value_that_does_not_change() {
    let given = |value: i64| json!({ "reachable": { "equals": [{ "result": [] }, { "value": value }] } });
    let outcomes = outcomes("App\\State\\SameAnswerWorkflow", json!({ "rules": { "One": given(1), "Two": given(2), "Ten": given(10), "All": given(22) } }));

    assert_eq!(
        outcomes.iter().map(|outcome| (outcome.check.as_str(), outcome.verdict)).collect::<Vec<_>>(),
        [("One", Verdict::Violated), ("Two", Verdict::Possible), ("Ten", Verdict::Violated), ("All", Verdict::Possible)]
    );
}

#[test]
fn suggestion_to_continue_does_not_change_in_a_task_and_is_absent_in_the_first_task() {
    let continues = json!({ "status": "continued" });
    let received = |count: i64| json!({ "equals": [{ "received": "order" }, { "value": count }] });
    let rules = json!({
        "Shipped": { "when": { "condition": { "and": [continues, received(1)] }, "then": { "completed": "ship" } } },
        "First": { "never": { "and": [continues, received(0)] } },
    });
    let outcomes = outcomes("App\\State\\SuggestedEndWorkflow", json!({ "signals": { "order": [["pen"]] }, "maxMessages": 1, "rules": rules }));

    assert_eq!(
        outcomes.iter().map(|outcome| (outcome.check.as_str(), outcome.verdict)).collect::<Vec<_>>(),
        [("Shipped", Verdict::Holds), ("ShippedApplies", Verdict::Possible), ("First", Verdict::Holds)]
    );
}

#[test]
fn new_answer_at_each_read_of_a_value_that_changes() {
    let rule = json!({ "reachable": { "equals": [{ "result": [] }, { "value": 1 }] } });
    let outcomes = outcomes("App\\State\\ChangingAnswerWorkflow", json!({ "rules": { "One": rule } }));

    assert_eq!(outcomes[0].verdict, Verdict::Possible);
}
