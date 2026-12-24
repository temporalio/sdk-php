use crate::promises::check;
use serde_json::json;

#[test]
fn each_option_in_a_chain() {
    let interval =
        "The tool does not know the value of new DateInterval() in ActivityOptionsWorkflow.php:30. It assumes that the constructor raises no PHP error.";
    check("App\\Options\\ActivityOptionsWorkflow", json!({}), 3, 1, &[interval]);
    for (class, distinct, paths) in
        [("LocalActivityOptionsWorkflow", 3, 1), ("ChildOptionsWorkflow", 5, 2), ("ContinueAsNewOptionsWorkflow", 3, 1), ("NexusOptionsWorkflow", 5, 2)]
    {
        check(&format!("App\\Options\\{class}"), json!({}), distinct, paths, &[]);
    }
}

#[test]
fn arguments_of_the_options_run_in_their_order() {
    check("App\\Options\\EvaluatedOptionsWorkflow", json!({}), 8, 2, &[]);
}

#[test]
fn options_of_a_timer_an_await_and_a_side_effect() {
    let assumptions = [
        "The tool does not know the duration of the timer in SmallOptionsWorkflow.php:23. It assumes that the duration is not negative and that the operation raises no PHP error.",
    ];
    check("App\\Options\\SmallOptionsWorkflow", json!({}), 4, 1, &assumptions);
}

#[test]
fn options_of_a_property_and_of_helper_methods() {
    check("App\\Options\\PropertyOptionsWorkflow", json!({}), 5, 1, &[]);
}

#[test]
fn cancellation_types_that_the_sdk_refuses() {
    for (class, distinct, paths) in [("RefusedActivityCancellationWorkflow", 2, 1), ("RefusedChildCancellationWorkflow", 3, 1), ("HelperAbandonWorkflow", 2, 1)]
    {
        check(&format!("App\\Options\\{class}"), json!({}), distinct, paths, &[]);
    }
}

#[test]
fn cancellation_types_before_and_after_the_start_command() {
    for (class, is_late, distinct, paths) in [
        ("ActivityWaitCancellationCompletedWorkflow", false, 2, 1),
        ("ActivityWaitCancellationCompletedWorkflow", true, 5, 2),
        ("ActivityTryCancelWorkflow", false, 2, 1),
        ("ActivityTryCancelWorkflow", true, 5, 2),
        ("NexusUnspecifiedWorkflow", false, 2, 1),
        ("NexusUnspecifiedWorkflow", true, 9, 4),
        ("NexusAbandonWorkflow", false, 2, 1),
        ("NexusAbandonWorkflow", true, 9, 4),
        ("NexusTryCancelWorkflow", false, 2, 1),
        ("NexusTryCancelWorkflow", true, 9, 4),
        ("NexusWaitRequestedWorkflow", false, 2, 1),
        ("NexusWaitRequestedWorkflow", true, 9, 4),
        ("NexusWaitCompletedWorkflow", false, 2, 1),
        ("NexusWaitCompletedWorkflow", true, 9, 4),
    ] {
        check(&format!("App\\Options\\{class}"), json!({ "arguments": [is_late] }), distinct, paths, &[]);
    }
}

#[test]
fn parent_close_policies() {
    for (policy, cancels, distinct, paths) in [
        ("Unspecified", false, 4, 2),
        ("Terminate", false, 4, 2),
        ("Terminate", true, 4, 2),
        ("Abandon", false, 4, 2),
        ("Abandon", true, 4, 2),
        ("RequestCancel", false, 4, 2),
        ("RequestCancel", true, 4, 2),
    ] {
        check(&format!("App\\Options\\ParentClose{policy}Workflow"), json!({ "arguments": [cancels] }), distinct, paths, &[]);
    }
}
