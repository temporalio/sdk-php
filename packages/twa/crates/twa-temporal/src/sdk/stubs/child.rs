use super::workflow::{Workflow, absent_method, signal};
use super::{Called, text};
use crate::declared::Interface;
use crate::sdk::child::{EXECUTE_CHILD_WORKFLOW, SIGNAL, takes};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    let workflow = Workflow::of(interface)?;
    let stub = Take::Field(0, vec!["stub"]);
    if workflow.is_handler(name) {
        let takes = takes([text(&workflow.name), Take::Parameter(1)], stub, &Options::of_the_stub(), text(&workflow.result));

        return Called::new(&EXECUTE_CHILD_WORKFLOW, takes, Some(workflow.handler));
    }

    match signal(interface, name) {
        Some((signal, method)) => Called::new(&SIGNAL, vec![stub, text(&signal), Take::Parameter(1)], Some(method)),
        None => Called::wrong(&absent_method(interface, name)),
    }
}
