use super::execute::{EXECUTE_CHILD_WORKFLOW, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub const EXECUTE: Method = Method {
    name: "Temporal\\Workflow\\ChildWorkflowStubInterface::execute",
    ..EXECUTE_CHILD_WORKFLOW
        .takes(|| takes([Take::Field(0, vec!["workflow"]), Take::Parameter(1)], Take::Field(0, vec!["stub"]), &Options::of_the_stub(), Take::Parameter(2)))
};
