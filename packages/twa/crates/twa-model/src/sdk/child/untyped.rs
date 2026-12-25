use super::execute::{EXECUTE_CHILD_WORKFLOW, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

pub const EXECUTE: Method = Method {
    name: "Temporal\\Workflow\\ChildWorkflowStubInterface::execute",
    ..EXECUTE_CHILD_WORKFLOW.takes(|| {
        let started = [Take::Field(0, vec!["stub"]), Take::Constant(Constant::Bool(true)), Take::Constant(Constant::Null)];

        takes([Take::Field(0, vec!["workflow"]), Take::Parameter(1)], started, &Options::of_the_stub(), Take::Parameter(2))
    })
};
