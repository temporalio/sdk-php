use super::model::operation;
use twa_model::sdk::{Attempts, Kind};

#[test]
fn activity_without_options() {
    let operation = operation("operation-activity", "yield Workflow::executeActivity('greet');");

    assert_eq!(operation.kind, Kind::Activity);
    assert_eq!(operation.result, None);
    assert_eq!(operation.limits.timeouts, [].into());
    assert_eq!(operation.limits.attempts, Some([Attempts::Unlimited].into()));
    assert_eq!(operation.limits.final_exceptions, []);
}

#[test]
fn activity_with_limits() {
    let options = "ActivityOptions::new()->withStartToCloseTimeout(10)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(2)->withNonRetryableExceptions([\\LogicException::class]))";
    let operation = operation("operation-limits", &format!("yield Workflow::executeActivity('greet', [], {options});"));

    assert_eq!(operation.limits.timeouts, [("startToCloseTimeout", Some([0, 10_000].into()))].into());
    assert_eq!(operation.limits.attempts, Some([Attempts::Unlimited, Attempts::Exactly(2)].into()));
    assert_eq!(operation.limits.final_exceptions, [Some("LogicException".into())]);
}

#[test]
fn activity_with_an_unknown_time() {
    let options = "ActivityOptions::new()->withHeartbeatTimeout(random_int(0, 5))";
    let operation = operation("operation-unknown", &format!("yield Workflow::executeActivity('greet', [], {options});"));

    assert_eq!(operation.limits.timeouts, [("heartbeatTimeout", None)].into());
}

#[test]
fn local_activity_of_a_stub() {
    let options = "LocalActivityOptions::new()->withScheduleToCloseTimeout(CarbonInterval::minutes(1))";
    let operation = operation("operation-local", &format!("yield Workflow::newActivityStub(LocalGreeter::class, {options})->greet('Ann');"));

    assert_eq!(operation.kind, Kind::LocalActivity);
    assert_eq!(operation.result.as_deref(), Some("string"));
    assert_eq!(operation.limits.timeouts, [("scheduleToCloseTimeout", Some([0, 60_000].into()))].into());
}

#[test]
fn child_workflow() {
    let options = "ChildWorkflowOptions::new()->withWorkflowRunTimeout(5)->withRetryOptions(RetryOptions::new())";
    let operation = operation("operation-child", &format!("yield Workflow::executeChildWorkflow('Ceremony', [], {options}, 'string');"));

    assert_eq!(operation.kind, Kind::ChildWorkflow);
    assert_eq!(operation.result.as_deref(), Some("string"));
    assert_eq!(operation.limits.timeouts, [("workflowRunTimeout", Some([0, 5_000].into()))].into());
    assert_eq!(operation.limits.attempts, Some([Attempts::Default, Attempts::Unlimited].into()));
}

#[test]
fn started_child_workflow() {
    let operation = operation("operation-started", "yield Workflow::newUntypedChildWorkflowStub('Ceremony')->start();");

    assert_eq!(operation.result, None);
    assert_eq!(operation.limits.attempts, Some([Attempts::Default].into()));
}

#[test]
fn nexus_operation() {
    let options = "NexusOperationOptions::new()->withEndpoint('words')->withService('words')->withScheduleToCloseTimeout(3)";
    let operation = operation("operation-nexus", &format!("yield Workflow::executeNexusOperation('to-latin', 'Ann', {options});"));

    assert_eq!(operation.kind, Kind::Nexus);
    assert_eq!(operation.limits.timeouts, [("scheduleToCloseTimeout", Some([0, 3_000].into()))].into());
}

#[test]
fn started_nexus_operation() {
    let options = "NexusOperationOptions::new()->withEndpoint('words')->withService('words')";
    let start = format!("yield Workflow::newUntypedNexusServiceStub({options})->start('to-latin', ['Ann'], WorkflowExecution::class);");

    assert_eq!(operation("operation-nexus-start", &start).result.as_deref(), Some("Temporal\\Workflow\\WorkflowExecution"));
}
