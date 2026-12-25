use crate::sdk::effects::{later, promised};
use crate::sdk::method::Method;
use crate::sdk::returned::returned;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;

pub const GET_RESULT: Method = Method::command("Temporal\\Workflow\\ChildWorkflowStubInterface::getResult", |operands| Effect {
    result: promised(returned(operands.get(1))),
    ..later(&[])
})
.takes(|| vec![Take::Field(0, vec!["stub"]), Take::Parameter(1)]);
