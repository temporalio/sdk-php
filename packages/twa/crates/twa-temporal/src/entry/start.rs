use super::builder::Builder;
use crate::sdk;
use crate::workflow::Workflow;
use twa_ir::graph::FunctionId;
use twa_php::bind::Bind;

const MAIN: &str = "main";

pub fn start(bind: &Bind<'_>, workflow: &Workflow) -> FunctionId {
    let mut builder = Builder::new(bind);
    let object = builder.object(&workflow.class);
    let arguments = builder.arguments(&workflow.input);
    if let Some(constructor) = &workflow.constructor {
        let values = if workflow.has_initial { arguments.clone() } else { vec![] };
        builder.call(object.clone(), &constructor.name, values);
    }
    builder.compute(sdk::row(MAIN).expect("the row that starts the main routine"), vec![object.clone()]);
    let value = builder.call(object, &workflow.start.name, arguments);

    builder.finish(&workflow.start.name, value, bind.index.routine(workflow.start.function).routine.is_coroutine)
}
