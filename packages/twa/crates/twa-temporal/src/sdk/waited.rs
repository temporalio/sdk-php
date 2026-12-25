use super::table::method;

pub const LOCK: &str = "Temporal\\Workflow\\Mutex::lock";

const RESULTS: [&str; 11] = [
    "React\\Promise\\all",
    "React\\Promise\\any",
    "React\\Promise\\race",
    "Temporal\\Promise::all",
    "Temporal\\Promise::any",
    "Temporal\\Promise::race",
    "Temporal\\Promise::some",
    "Temporal\\Workflow::timer",
    "Temporal\\Workflow\\ChildWorkflowStubInterface::getExecution",
    "Temporal\\Workflow\\ChildWorkflowStubInterface::getResult",
    "Temporal\\Workflow\\NexusOperationHandle::getResult",
];

pub fn is_waited(name: &str) -> bool {
    RESULTS.contains(&name) || method(name).is_some_and(|method| method.awaits || method.operation.is_some())
}
