use super::execute_operation::{EXECUTE_NEXUS_OPERATION, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub const EXECUTE: Method = Method {
    name: "Temporal\\Workflow\\NexusServiceStubInterface::execute",
    ..EXECUTE_NEXUS_OPERATION.takes(|| takes([Take::Parameter(1), Take::Parameter(2)], &Options::of_the_stub(), Take::Parameter(3)))
};
