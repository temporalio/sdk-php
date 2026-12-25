use twa_temporal::sdk::{is_waited, methods};

#[test]
fn the_code_must_wait_for_these_promises() {
    let mut waited: Vec<_> = methods().map(|method| method.name).filter(|name| is_waited(name)).collect();
    waited.sort_unstable();
    let expected = [
        "React\\Promise\\all",
        "React\\Promise\\any",
        "React\\Promise\\race",
        "Temporal\\Promise::all",
        "Temporal\\Promise::any",
        "Temporal\\Promise::race",
        "Temporal\\Promise::some",
        "Temporal\\Workflow::await",
        "Temporal\\Workflow::awaitWithTimeout",
        "Temporal\\Workflow::executeActivity",
        "Temporal\\Workflow::executeChildWorkflow",
        "Temporal\\Workflow::executeNexusOperation",
        "Temporal\\Workflow::timer",
        "Temporal\\Workflow\\ActivityStubInterface::execute",
        "Temporal\\Workflow\\ChildWorkflowStubInterface::execute",
        "Temporal\\Workflow\\ChildWorkflowStubInterface::getExecution",
        "Temporal\\Workflow\\ChildWorkflowStubInterface::getResult",
        "Temporal\\Workflow\\ChildWorkflowStubInterface::signal",
        "Temporal\\Workflow\\ChildWorkflowStubInterface::start",
        "Temporal\\Workflow\\ExternalWorkflowStubInterface::cancel",
        "Temporal\\Workflow\\ExternalWorkflowStubInterface::signal",
        "Temporal\\Workflow\\NexusOperationHandle::getResult",
        "Temporal\\Workflow\\NexusServiceStubInterface::execute",
        "Temporal\\Workflow\\NexusServiceStubInterface::start",
    ];

    assert_eq!(waited, expected);
}
