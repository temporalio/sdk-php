use super::{findings, found};

#[test]
fn dropped_promise() {
    let workflow = "DroppedPromiseWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [29, 9, 664, 699]),
            found(workflow, "Temporal\\Workflow::executeChildWorkflow()", "dropped promise", [30, 9, 709, 727]),
            found(workflow, "Temporal\\Workflow::await()", "dropped promise", [31, 9, 737, 776]),
            found(workflow, "Temporal\\Workflow::awaitWithTimeout()", "dropped promise", [32, 9, 786, 839]),
            found(workflow, "Temporal\\Workflow::timer()", "dropped promise", [33, 9, 849, 867]),
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [34, 9, 877, 924]),
            found(workflow, "Temporal\\Workflow::executeChildWorkflow()", "dropped promise", [35, 9, 934, 973]),
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [36, 9, 983, 1027]),
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [37, 9, 1037, 1083]),
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [38, 9, 1093, 1151]),
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [41, 13, 1210, 1245]),
        ]
    );
}

#[test]
fn used_promise_is_no_finding() {
    assert_eq!(findings("UsedPromiseWorkflow"), vec![]);
}

#[test]
fn forgotten_timer() {
    let findings = findings("ForgottenTimerWorkflow");

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].construct, "Temporal\\Workflow::timer()");
    assert_eq!(findings[0].reason, "dropped promise");
    assert_eq!(findings[0].line, 18);
}
