use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const NEW_CONTINUE_AS_NEW_STUB: Method =
    Method::object("Temporal\\Workflow::newContinueAsNewStub", "Temporal\\Internal\\Workflow\\ContinueAsNewProxy", &["contract", "options"], || {
        vec![Take::Parameter(0), Take::Parameter(1)]
    });
