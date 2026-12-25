use super::model::{assert_at_the_end, assert_sent};

const SENT: &str = "state.operations[1].name, state.operations[1].args, state.operations[1].wait";
const OPTIONS: &str = "ChildWorkflowOptions::new()->withWorkflowId('own')";
const STUB: &str = "$child = Workflow::newChildWorkflowStub(Ceremony::class);";
const UNTYPED: &str = "$child = Workflow::newUntypedChildWorkflowStub('Ceremony');";

#[test]
fn execute_child_workflow() {
    let body = "return yield Workflow::executeChildWorkflow('Ceremony', ['Ann']);";

    assert_at_the_end("execute-child", body, &format!("<<{SENT}, state.result>>"), "<<\"Ceremony\", <<\"Ann\">>, FALSE, \"done\">>");
}

#[test]
fn child_workflow_stub() {
    let body = format!("return yield Workflow::newChildWorkflowStub(Ceremony::class, {OPTIONS})->hold('Ann');");

    assert_at_the_end("child-stub", &body, &format!("<<{SENT}, state.result>>"), "<<\"Ceremony\", <<\"Ann\">>, FALSE, \"done\">>");
}

#[test]
fn second_call_of_a_child_workflow_stub() {
    let body = format!("{STUB} yield $child->hold('Ann'); yield $child->hold('Ann');");
    let message = "\"The given stub class \\\"Greetings\\\\Ceremony\\\" does not contain a workflow or signal method named \\\"hold\\\"\"";

    assert_at_the_end("child-stub-again", &body, "state.phpError.message", message);
}

#[test]
fn signal_of_a_child_workflow_stub() {
    let body = format!("{STUB} $child->hold('Ann'); yield $child->invite('Bob');");

    assert_sent("child-stub-signal", &body, "SignalExternalWorkflow", "<<sent.name, sent.args>>", "<<\"guest\", <<\"Bob\">>>>");
}

#[test]
fn query_of_a_child_workflow_stub() {
    let body = format!("{STUB} $child->hold('Ann'); $child->guests();");
    let message = "\"The method named \\\"guests\\\" (guests) cannot be executed from a child workflow stub. Only workflow and signal methods are allowed\"";

    assert_at_the_end("child-stub-query", &body, "state.phpError.message", message);
}

#[test]
fn identifier_of_a_child_workflow() {
    let body = format!("return yield Workflow::executeChildWorkflow('Ceremony', [], {OPTIONS});");

    assert_sent("execute-child-identifier", &body, "ExecuteChildWorkflow", "sent.workflowId", "\"own\"");
}

#[test]
fn execute_of_an_untyped_child_workflow() {
    let body = format!("{UNTYPED} return yield $child->execute(['Ann']);");

    assert_at_the_end("child-execute", &body, &format!("<<{SENT}, state.result>>"), "<<\"Ceremony\", <<\"Ann\">>, FALSE, \"done\">>");
}

#[test]
fn start_and_result_of_a_child_workflow() {
    let body = format!("{UNTYPED} yield $child->start('Ann'); return yield $child->getResult();");

    assert_at_the_end("child-result", &body, "<<state.operations[1].args, state.result>>", "<<<<\"Ann\">>, \"done\">>");
}

#[test]
fn result_of_a_child_workflow_that_did_not_start() {
    assert_at_the_end("child-result-early", &format!("{UNTYPED} yield $child->getResult();"), "state.result.class", "\"TypeError\"");
}

#[test]
fn execution_of_a_child_workflow() {
    let body = format!("{UNTYPED} $child->execute(); yield $child->getExecution();");

    assert_at_the_end("child-execution", &body, "state.status", "\"completed\"");
}

#[test]
fn signal_of_an_untyped_child_workflow() {
    let body = format!("{UNTYPED} yield $child->start(); yield $child->signal('guest', ['Bob']);");

    assert_sent("child-signal", &body, "SignalExternalWorkflow", "<<sent.name, sent.args>>", "<<\"guest\", <<\"Bob\">>>>");
}

#[test]
fn type_of_a_child_workflow() {
    assert_at_the_end("child-type", &format!("{UNTYPED} return $child->getChildWorkflowType();"), "state.result", "\"Ceremony\"");
}

#[test]
fn options_of_a_child_workflow() {
    let body = format!("return Workflow::newUntypedChildWorkflowStub('Ceremony', {OPTIONS})->getOptions()->workflowId;");

    assert_at_the_end("child-options", &body, "state.result", "\"own\"");
}

#[test]
fn execute_child_workflow_with_a_refused_cancellation() {
    let options = "ChildWorkflowOptions::new()->withChildWorkflowCancellationType(ChildWorkflowCancellationType::ABANDON)";
    let body = format!("return yield Workflow::executeChildWorkflow('Ceremony', [], {options});");

    assert_at_the_end("execute-child-refused", &body, "state.result.previous.message", "\"Option #3 is currently not supported\"");
}

#[test]
fn execute_child_workflow_with_options() {
    let cancellation = "withChildWorkflowCancellationType(ChildWorkflowCancellationType::WAIT_CANCELLATION_COMPLETED)";
    let options = format!("{OPTIONS}->{cancellation}->withParentClosePolicy(ParentClosePolicy::POLICY_ABANDON)");
    let body = format!("return yield Workflow::executeChildWorkflow('Ceremony', ['Ann'], {options});");

    assert_sent("execute-child-options", &body, "ExecuteChildWorkflow", "<<sent.wait, sent.workflowId, sent.abandoned>>", "<<TRUE, \"own\", TRUE>>");
}

#[test]
fn named_arguments_of_a_child_workflow_stub() {
    let body = "return yield Workflow::newChildWorkflowStub(Ceremony::class)->hold(place: 'park', name: 'Ann');";

    assert_sent("child-stub-names", body, "ExecuteChildWorkflow", "sent.args", "<<\"Ann\", \"park\">>");
}

#[test]
fn named_arguments_of_a_signal_of_a_child() {
    let body = &format!("{STUB} $child->hold('Ann'); yield $child->invite(name: 'Bob');");

    assert_sent("child-signal-names", body, "SignalExternalWorkflow", "sent.args", "<<\"Bob\", \"main\">>");
}
