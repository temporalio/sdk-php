use super::{result, sent};

#[test]
fn signal_of_an_external_workflow_stub() {
    let body = "yield Workflow::newExternalWorkflowStub(Ceremony::class, new WorkflowExecution('own'))->invite('Bob');";

    assert_eq!(sent("external-signal_of_an_external_workflow_stub", body), ["SignalExternalWorkflow('own', 'guest', ['Bob'])"]);
}

#[test]
fn wrong_method_of_an_external_workflow_stub() {
    let body = "yield Workflow::newExternalWorkflowStub(Ceremony::class, new WorkflowExecution('own'))->hold('Bob');";

    assert_eq!(
        sent("external-wrong_method_of_an_external_workflow_stub", body),
        [
            "wrong use of the SDK('BadMethodCallException', 'External workflows only support signal methods, however the called method named \"hold\" of external workflow \"Greetings\\Ceremony\" is not valid signal method.')"
        ]
    );
}

#[test]
fn signal_of_an_untyped_external_workflow() {
    let body = "yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('own'))->signal('guest', ['Bob']);";

    assert_eq!(sent("external-signal_of_an_untyped_external_workflow", body), ["SignalExternalWorkflow('own', 'guest', ['Bob'])"]);
}

#[test]
fn cancellation_of_an_external_workflow() {
    let body = "yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('own'))->cancel();";

    assert_eq!(sent("external-cancellation_of_an_external_workflow", body), ["CancelExternalWorkflow('own')"]);
}

#[test]
fn execution_of_an_external_workflow() {
    let body = "return Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('own'))->getExecution()->getID();";

    assert_eq!(result("external-execution_of_an_external_workflow", body), "'own'");
}

#[test]
fn named_arguments_of_an_external_workflow_stub() {
    let body = "yield Workflow::newExternalWorkflowStub(Ceremony::class, new WorkflowExecution('own'))->invite(table: 'side', name: 'Bob');";

    assert_eq!(sent("external-named_arguments_of_an_external_workflow_stub", body), ["SignalExternalWorkflow('own', 'guest', ['Bob', 'side'])"]);
}
