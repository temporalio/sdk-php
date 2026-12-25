use super::execute_operation::{EXECUTE_NEXUS_OPERATION, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub const EXECUTE: Method = Method {
    name: "Temporal\\Workflow\\NexusServiceStubInterface::execute",
    ..EXECUTE_NEXUS_OPERATION.takes(|| {
        let service = Take::Field(0, vec!["options", "service"]);

        takes([Take::Parameter(1), Take::Parameter(2)], service, &Options::of_the_stub(), false, Take::Parameter(3))
    })
};
