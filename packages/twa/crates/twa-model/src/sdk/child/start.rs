use super::execute::{EXECUTE_CHILD_WORKFLOW, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

pub const START: Method = Method {
    name: "Temporal\\Workflow\\ChildWorkflowStubInterface::start",
    ..EXECUTE_CHILD_WORKFLOW.takes(|| {
        let started = [Take::Field(0, vec!["stub"]), Take::Constant(Constant::Bool(false)), Take::Constant(Constant::Null)];
        let result = Take::Constant(Constant::text("Temporal\\Workflow\\WorkflowExecution"));

        takes([Take::Field(0, vec!["workflow"]), Take::Parameter(1)], started, &Options::of_the_stub(), result)
    })
};
