use super::execute_operation::{EXECUTE_NEXUS_OPERATION, TIMEOUTS, operation, takes};
use crate::sdk::effects::named;
use crate::sdk::method::Method;
use crate::sdk::operation::{Kind, Operation};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

const RESULT: usize = TIMEOUTS + Kind::Nexus.timeouts().len();

pub const START: Method = Method {
    name: "Temporal\\Workflow\\NexusServiceStubInterface::start",
    operation: Some(|operands| Operation { result: named(operands.get(RESULT)), ..operation(operands) }),
    ..EXECUTE_NEXUS_OPERATION.takes(|| {
        let service = Take::Field(0, vec!["options", "service"]);
        let handle = Take::Constant(Constant::text("Temporal\\Workflow\\NexusOperationHandle"));

        let mut takes = takes([Take::Parameter(1), Take::Parameter(2)], service, &Options::of_the_stub(), true, handle);
        takes.push(Take::Parameter(3));

        takes
    })
};
