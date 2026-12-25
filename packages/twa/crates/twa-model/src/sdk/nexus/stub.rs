use crate::sdk::method::Method;
use crate::sdk::takes::Take;

pub const NEW_NEXUS_SERVICE_STUB: Method =
    Method::object("Temporal\\Workflow::newNexusServiceStub", "Temporal\\Internal\\Workflow\\NexusServiceProxy", &["contract", "options"], || {
        vec![Take::Parameter(0), Take::Parameter(1)]
    });

pub const NEW_UNTYPED_NEXUS_SERVICE_STUB: Method =
    Method::object("Temporal\\Workflow::newUntypedNexusServiceStub", "Temporal\\Internal\\Workflow\\NexusOperationStub", &["options"], || {
        vec![Take::Parameter(0)]
    });
