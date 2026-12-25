use crate::declared::{Interface, short_name};
use std::rc::Rc;
use twa_php::index::class::Method;

pub(super) struct Workflow {
    pub name: String,
    pub result: String,
    pub handler: Rc<Method>,
}

impl Workflow {
    pub fn of(interface: &Interface<'_>) -> Option<Self> {
        let (handler, attribute) = interface.methods("Temporal\\Workflow\\WorkflowMethod").into_iter().next()?;
        let (declaring, _) = interface.declaring("Temporal\\Workflow\\WorkflowInterface")?;
        let declared = interface.attribute(&handler.name, "Temporal\\Workflow\\ReturnType").and_then(|attribute| attribute.text(0, "name"));

        Some(Self {
            name: attribute.text(0, "name").unwrap_or_else(|| short_name(declaring.name()).into()),
            result: declared.unwrap_or_else(|| interface.result(&handler)),
            handler,
        })
    }

    pub fn is_handler(&self, name: &str) -> bool {
        *self.handler.name == *name
    }
}

pub(super) fn signal(interface: &Interface<'_>, name: &str) -> Option<(String, Rc<Method>)> {
    let methods = interface.methods("Temporal\\Workflow\\SignalMethod");
    let (method, attribute) = methods.into_iter().find(|(method, _)| *method.name == *name)?;

    Some((attribute.text(0, "name").unwrap_or_else(|| method.name.to_string()), method))
}

pub(super) fn absent_method(interface: &Interface<'_>, name: &str) -> String {
    format!("The given stub class \"{}\" does not contain a workflow method named \"{name}\"", interface.name())
}
