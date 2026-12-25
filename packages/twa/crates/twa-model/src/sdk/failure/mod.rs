mod application_failure;
mod canceled_failure;
mod getters;

use super::method::Method;

pub(super) use getters::GETTERS;

pub(super) const METHODS: &[Method] = &[application_failure::APPLICATION_FAILURE, canceled_failure::CANCELED_FAILURE];

pub(super) fn refused_cancellation(class: &str, cancellation: &str) -> String {
    let class = class.replace('\\', "\\\\");
    let previous = format!("Throwable(\"InvalidArgumentException\", \"Option #{cancellation} is currently not supported\", Null)");
    let message = format!("\"Unable to marshal field `WaitForCancellation` of class {class}.\"");

    format!("[call |-> \"throw\", value |-> Throwable(\"MarshallerException\", {message}, {previous}), misused |-> FALSE]")
}
