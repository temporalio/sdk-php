use crate::sdk::effects::{later, promised};
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const GET_EXECUTION: Method = Method::new(
    "Temporal\\Workflow\\ChildWorkflowStubInterface::getExecution",
    |_| Effect { result: promised(Content::instance("Temporal\\Workflow\\WorkflowExecution".into())), ..later(&[]) },
    Form::Value(|given| format!("[promise |-> {}.heap[{}.object].execution]", given.state, given.operand(0))),
)
.takes(|| vec![Take::Field(0, vec!["stub"])]);
