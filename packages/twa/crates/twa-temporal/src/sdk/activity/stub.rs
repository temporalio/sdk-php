use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const NEW_ACTIVITY_STUB: Method =
    Method::object("Temporal\\Workflow::newActivityStub", "Temporal\\Internal\\Workflow\\ActivityProxy", &["contract", "options"], || {
        vec![Take::Parameter(0), Take::Parameter(1)]
    });

pub const NEW_UNTYPED_ACTIVITY_STUB: Method =
    Method::object("Temporal\\Workflow::newUntypedActivityStub", "Temporal\\Internal\\Workflow\\ActivityStub", &["options"], || vec![Take::Parameter(0)]);
