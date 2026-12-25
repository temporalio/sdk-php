use super::workflow::{Workflow, absent_method};
use super::{Called, text};
use crate::declared::Interface;
use crate::sdk::takes::Take;
use crate::sdk::workflow::CONTINUE_AS_NEW;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    let workflow = Workflow::of(interface)?;
    if !workflow.is_handler(name) {
        return Called::wrong(&absent_method(interface, name));
    }

    Called::new(&CONTINUE_AS_NEW, vec![text(&workflow.name), Take::Parameter(1)], Some(workflow.handler))
}
