use crate::sdk::effects::sending;
use crate::sdk::method::{Form, Method};
use crate::sdk::operation::{external, texts};
use crate::sdk::takes::Take;

pub const SIGNAL: Method = Method {
    operation: Some(|operands| external(texts(&operands[1]))),
    compared: Some(&[0, 1]),
    ..Method::new(
        "Temporal\\Workflow\\ExternalWorkflowStubInterface::signal",
        |_| sending("SignalExternalWorkflow"),
        Form::Command(|given| {
            let [workflow, name, ..] = given.operands else { unreachable!("the operands of a signal") };

            format!("[call |-> \"signalExternal\", workflow |-> {workflow}, name |-> {name}, args |-> {}]", given.payloads(2))
        }),
    )
    .takes(|| vec![Take::Field(0, vec!["execution", "id"]), Take::Parameter(1), Take::Parameter(2)])
};
