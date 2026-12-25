use super::{result, sent};

#[test]
fn execute_child_workflow() {
    let body = "return yield Workflow::executeChildWorkflow('Ceremony', ['Ann']);";

    assert_eq!(sent("child-execute_child_workflow", body), ["ExecuteChildWorkflow('Ceremony', ['Ann'])"]);
}

#[test]
fn child_workflow_stub() {
    let body = "return yield Workflow::newChildWorkflowStub(Ceremony::class, ChildWorkflowOptions::new()->withWorkflowId('own'))->hold('Ann');";

    assert_eq!(
        sent("child-child_workflow_stub", body),
        [
            "ExecuteChildWorkflow('Ceremony', ['Ann'], null|Temporal\\Workflow\\ChildWorkflowStubInterface, 2, null|'own', 'int', 1, null, null, new DateInterval, null, new DateInterval)"
        ]
    );
}

#[test]
fn signal_of_a_child_workflow_stub() {
    let body = "$child = Workflow::newChildWorkflowStub(Ceremony::class); $child->hold('Ann'); yield $child->invite('Bob');";

    assert_eq!(
        sent("child-signal_of_a_child_workflow_stub", body),
        [
            "ExecuteChildWorkflow('Ceremony', ['Ann'], null|Temporal\\Workflow\\ChildWorkflowStubInterface, null, null, 'int')",
            "SignalExternalWorkflow(null|Temporal\\Workflow\\ChildWorkflowStubInterface, 'guest', ['Bob'])"
        ]
    );
}

#[test]
fn query_of_a_child_workflow_stub() {
    let body = "$child = Workflow::newChildWorkflowStub(Ceremony::class); $child->guests();";

    assert_eq!(
        sent("child-query_of_a_child_workflow_stub", body),
        ["wrong use of the SDK('BadMethodCallException', 'The given stub class \"Greetings\\Ceremony\" does not contain a workflow method named \"guests\"')"]
    );
}

#[test]
fn identifier_of_a_child_workflow() {
    let body = "yield Workflow::executeChildWorkflow('Ceremony', [], ChildWorkflowOptions::new()->withWorkflowId('own'));";

    assert_eq!(
        sent("child-identifier_of_a_child_workflow", body),
        ["ExecuteChildWorkflow('Ceremony', [], null, 2, null|'own', null, 1, null, null, new DateInterval, null, new DateInterval)"]
    );
}

#[test]
fn execute_of_an_untyped_child_workflow() {
    let body = "$child = Workflow::newUntypedChildWorkflowStub('Ceremony'); return yield $child->execute(['Ann']);";

    assert_eq!(sent("child-execute_of_an_untyped_child_workflow", body), ["ExecuteChildWorkflow('Ceremony', ['Ann'], mixed)"]);
}

#[test]
fn start_of_an_untyped_child_workflow() {
    let body = "$child = Workflow::newUntypedChildWorkflowStub('Ceremony'); yield $child->start('Ann');";

    assert_eq!(
        sent("child-start_of_an_untyped_child_workflow", body),
        ["ExecuteChildWorkflow('Ceremony', ['Ann'], mixed, null, null, 'Temporal\\Workflow\\WorkflowExecution')"]
    );
}

#[test]
fn signal_of_an_untyped_child_workflow() {
    let body = "$child = Workflow::newUntypedChildWorkflowStub('Ceremony'); yield $child->signal('guest', ['Bob']);";

    assert_eq!(sent("child-signal_of_an_untyped_child_workflow", body), ["SignalExternalWorkflow(mixed, 'guest', ['Bob'])"]);
}

#[test]
fn type_of_a_child_workflow() {
    let body = "$child = Workflow::newUntypedChildWorkflowStub('Ceremony'); return $child->getChildWorkflowType();";

    assert_eq!(result("child-type_of_a_child_workflow", body), "'Ceremony'");
}

#[test]
fn options_of_a_child_workflow() {
    let body = "return Workflow::newUntypedChildWorkflowStub('Ceremony', ChildWorkflowOptions::new()->withWorkflowId('own'))->getOptions()->workflowId;";

    assert_eq!(result("child-options_of_a_child_workflow", body), "null|'own'");
}

#[test]
fn named_arguments_of_a_child_workflow_stub() {
    let body = "yield Workflow::newChildWorkflowStub(Ceremony::class)->hold(place: 'park', name: 'Ann');";

    assert_eq!(
        sent("child-named_arguments_of_a_child_workflow_stub", body),
        ["ExecuteChildWorkflow('Ceremony', ['Ann', 'park'], null|Temporal\\Workflow\\ChildWorkflowStubInterface, null, null, 'int')"]
    );
}

#[test]
fn named_arguments_of_a_signal_of_a_child() {
    let body = "$child = Workflow::newChildWorkflowStub(Ceremony::class); yield $child->invite(name: 'Bob');";

    assert_eq!(
        sent("child-named_arguments_of_a_signal_of_a_child", body),
        ["SignalExternalWorkflow(null|Temporal\\Workflow\\ChildWorkflowStubInterface, 'guest', ['Bob', 'main'])"]
    );
}
