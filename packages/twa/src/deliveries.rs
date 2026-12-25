use crate::ast::Parameter;
use crate::project::Project;

pub struct Handler {
    pub name: String,
    pub needed: usize,
}

pub fn handlers(project: &Project, class: &str, kind: &str, message: &str) -> Vec<Handler> {
    let declared = project.workflow(class).ok().and_then(|workflow| {
        let methods = if kind == "signal" { workflow.signals } else { workflow.updates };
        let (_, method) = methods.into_iter().find(|(name, _)| name == message)?;
        project.method(class, &method).ok().flatten()
    });
    let declared = declared.map(|method| Handler { name: format!("{}(). The method", method.name), needed: needed(&method.parameters) });
    let registrations = project.registrations(class).unwrap_or_default();
    let registered = registrations.into_iter().filter(|registration| registration.kind == kind && registration.name.as_deref() == Some(message));
    let registered = registered.map(|registration| Handler {
        name: format!("the handler of {message}. The handler"),
        needed: registration.handler.map_or(0, |handler| needed(&handler.parameters)),
    });

    declared.into_iter().chain(registered).collect()
}

pub fn needed(parameters: &[Parameter]) -> usize {
    parameters.iter().rposition(|parameter| parameter.default.is_none() && !parameter.variadic).map_or(0, |last| last + 1)
}
