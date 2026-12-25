use crate::sdk::effects::sending;
use crate::sdk::method::{Form, Method};
use crate::sdk::operation::{external, texts};
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

pub const SIGNAL: Method = Method {
    operation: Some(|operands| external(texts(&operands[1]))),
    compared: Some(&[0, 1]),
    ..Method::new(
        "Temporal\\Workflow\\ChildWorkflowStubInterface::signal",
        |_| sending("SignalExternalWorkflow"),
        Form::Command(|given| {
            let [stub, name, _, missing] = given.operands else { unreachable!("the operands of a signal") };

            format!("[call |-> \"signalChild\", stub |-> {stub}.object, name |-> {name}, args |-> {}, missing |-> {missing}]", given.payloads(2))
        }),
    )
    .takes(|| vec![Take::Field(0, vec!["stub"]), Take::Parameter(1), Take::Parameter(2), Take::Constant(Constant::Null)])
};
