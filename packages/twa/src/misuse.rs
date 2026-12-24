use crate::ast::{Argument, Node, Parameter};
use crate::deliveries::needed;
use crate::project::Workflow;

pub const BAD_METHOD_CALL: &str = "BadMethodCallException";
pub const ARGUMENT_COUNT: &str = "ArgumentCountError";
pub const INVALID_ARGUMENT: &str = "Temporal\\Exception\\InvalidArgumentException";
pub const INVALID_NEXUS_ARGUMENT: &str = "InvalidArgumentException";

pub fn absent_activity(class: &str, name: &str) -> String {
    format!("The given stub class \"{class}\" does not contain an activity method named \"{name}\"")
}

pub fn absent_workflow_method(class: &str, name: &str) -> String {
    format!("The given stub class \"{class}\" does not contain a workflow method named \"{name}\"")
}

pub fn absent_child_signal(class: &str, name: &str, workflow: &Workflow) -> String {
    match workflow.queries.iter().find(|(_, method)| method == name) {
        Some((query, _)) => {
            format!("The method named \"{name}\" ({query}) cannot be executed from a child workflow stub. Only workflow and signal methods are allowed")
        }
        None => format!("The given stub class \"{class}\" does not contain a workflow or signal method named \"{name}\""),
    }
}

pub fn absent_external_signal(class: &str, name: &str) -> String {
    format!(
        "External workflows only support signal methods, however the called method named \"{name}\" of external workflow \"{class}\" is not valid signal method."
    )
}

pub fn absent_operation(class: &str, name: &str) -> String {
    format!("Nexus service \"{class}\" has no operation method \"{name}\". Did you forget the #[Operation] attribute on the method?")
}

pub fn too_many_arguments(owner: &str, method: &str, defined: usize, passed: usize) -> String {
    format!("Too many arguments passed to {owner}::{method}(): defined {defined}, got {passed}.")
}

pub fn conflicting_argument(owner: &str, method: &str, parameters: &[Parameter], name: &str) -> String {
    let position = parameters.iter().position(|parameter| parameter.name == name).unwrap_or_default();
    format!("Parameter #{position} ${name} of {owner}::{method}() received two conflicting arguments - named and positional.")
}

pub fn missing_argument(name: &str) -> String {
    format!("Missing argument `{name}`.")
}

pub fn too_few_arguments(receiver: &str, owner: &str, method: &str, parameters: &[Parameter], arguments: &[Argument]) -> Option<String> {
    let required = needed(parameters);
    let is_unpacked = arguments.iter().any(|argument| matches!(argument.value.node, Node::Unpack(_)));
    let bound = if required == parameters.len() { "exactly" } else { "at least" };
    let passed = arguments.len();

    (!is_unpacked && passed < required).then(|| {
        format!("Too few arguments to function {owner}::{method}(), {passed} passed and {bound} {required} expected. The {receiver} raises this error, not this workflow. The call is")
    })
}
