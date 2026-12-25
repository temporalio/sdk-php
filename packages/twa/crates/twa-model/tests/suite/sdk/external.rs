use super::model::{assert_at_the_end, assert_sent};

const SENT: &str = "<<sent.workflow, sent.name, sent.args>>";

#[test]
fn signal_of_an_external_workflow_stub() {
    let body = "yield Workflow::newExternalWorkflowStub(Ceremony::class, new WorkflowExecution('own'))->invite('Bob');";

    assert_sent("external-stub", body, "SignalExternalWorkflow", SENT, "<<\"own\", \"guest\", <<\"Bob\">>>>");
}

#[test]
fn wrong_method_of_an_external_workflow_stub() {
    let body = "yield Workflow::newExternalWorkflowStub(Ceremony::class, new WorkflowExecution('own'))->hold('Bob');";
    let message = "\"External workflows only support signal methods, however the called method named \\\"hold\\\" of external workflow \\\"Greetings\\\\Ceremony\\\" is not valid signal method.\"";

    assert_at_the_end("external-stub-wrong", body, "state.phpError.message", message);
}

#[test]
fn signal_of_an_untyped_external_workflow() {
    let body = "yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('own'))->signal('guest', ['Bob']);";

    assert_sent("external-signal", body, "SignalExternalWorkflow", SENT, "<<\"own\", \"guest\", <<\"Bob\">>>>");
}

#[test]
fn cancellation_of_an_external_workflow() {
    let body = "yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('own'))->cancel();";

    assert_sent("external-cancel", body, "CancelExternalWorkflow", "sent.workflow", "\"own\"");
}

#[test]
fn execution_of_an_external_workflow() {
    let body = "return Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('own'))->getExecution()->getID();";

    assert_at_the_end("external-execution", body, "state.result", "\"own\"");
}

#[test]
fn named_arguments_of_an_external_workflow_stub() {
    let body = "yield Workflow::newExternalWorkflowStub(Ceremony::class, new WorkflowExecution('own'))->invite(table: 'side', name: 'Bob');";

    assert_sent("external-stub-names", body, "SignalExternalWorkflow", "sent.args", "<<\"Bob\", \"side\">>");
}
