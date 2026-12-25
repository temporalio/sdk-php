use crate::sdk::effects::{later, promised};
use crate::sdk::method::Method;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const GET_EXECUTION: Method = Method::value("Temporal\\Workflow\\ChildWorkflowStubInterface::getExecution", |_| Effect {
    result: promised(Content::instance("Temporal\\Workflow\\WorkflowExecution".into())),
    ..later(&[])
})
.takes(|| vec![Take::Field(0, vec!["stub"])]);
