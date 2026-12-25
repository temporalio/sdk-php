use super::execute_operation::{EXECUTE_NEXUS_OPERATION, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

pub const START: Method = Method {
    name: "Temporal\\Workflow\\NexusServiceStubInterface::start",
    ..EXECUTE_NEXUS_OPERATION.takes(|| {
        let handle = Take::Constant(Constant::text("Temporal\\Workflow\\NexusOperationHandle"));
        let mut takes = takes([Take::Parameter(1), Take::Parameter(2)], &Options::of_the_stub(), handle);
        takes.push(Take::Parameter(3));

        takes
    })
};
