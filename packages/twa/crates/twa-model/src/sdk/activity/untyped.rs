use super::execute::{EXECUTE_ACTIVITY, takes};
use crate::sdk::method::Method;
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub const EXECUTE: Method = Method {
    name: "Temporal\\Workflow\\ActivityStubInterface::execute",
    ..EXECUTE_ACTIVITY.takes(|| takes([Take::Parameter(1), Take::Parameter(2)], Take::Parameter(4), &Options::of_the_stub(), None, Take::Parameter(3)))
};
