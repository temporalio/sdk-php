use super::workflow::{Workflow, absent_method, signal};
use super::{Called, text};
use crate::declared::Interface;
use crate::sdk::child::{ABSENT_METHOD, EXECUTE_CHILD_WORKFLOW, SIGNAL, takes};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    let workflow = Workflow::of(interface)?;
    let stub = Take::Field(0, vec!["stub"]);
    let signal = signal(interface, name);
    if workflow.is_handler(name) {
        let again = text(&started(interface, name));
        let started = [stub, Take::Constant(Constant::Bool(true)), again];
        let takes = takes([text(&workflow.name), Take::Parameter(1)], started, &Options::of_the_stub(), text(&workflow.result));

        return Called::new(&EXECUTE_CHILD_WORKFLOW, takes, Some(workflow.handler));
    }
    let absent = text(&absent_method(interface, name));
    match signal {
        Some((signal, method)) => Called::new(&SIGNAL, vec![stub, text(&signal), Take::Parameter(1), absent], Some(method)),
        None => Called::new(&ABSENT_METHOD, vec![stub, absent, text(&started(interface, name))], None),
    }
}

fn started(interface: &Interface<'_>, name: &str) -> String {
    let queries = interface.methods("Temporal\\Workflow\\QueryMethod");
    let query = queries.into_iter().find(|(method, _)| *method.name == *name);
    match query {
        Some((_, attribute)) => {
            let query = attribute.text(0, "name").unwrap_or_else(|| name.into());

            format!("The method named \"{name}\" ({query}) cannot be executed from a child workflow stub. Only workflow and signal methods are allowed")
        }
        None => format!("The given stub class \"{}\" does not contain a workflow or signal method named \"{name}\"", interface.name()),
    }
}
