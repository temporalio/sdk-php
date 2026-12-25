use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const CANCELED_FAILURE: Method = Method::new(
    "Temporal\\Exception\\Failure\\CanceledFailure::__construct",
    |_| instance("Temporal\\Exception\\Failure\\CanceledFailure"),
    Form::Value(|given| format!("Throwable(\"CanceledFailure\", {}, {})", given.operand(0), given.operand(2))),
);
