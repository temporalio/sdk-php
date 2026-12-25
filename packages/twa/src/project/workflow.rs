use super::Project;
use super::attributes::attribute;
use super::registrations::Registration;
use super::short_name::short_name;
use crate::ast::{Function, Hint, Node};
use crate::error::{Error, INSTALL, Result};
use crate::loadable::accept_loadable;
use crate::locked_sdk::accept_locked_sdk;
use crate::project::WORKFLOW_INTERFACE;
use crate::sdk::accept_sdk;
use crate::types::argument;

const WORKFLOW_METHOD: &str = "Temporal\\Workflow\\WorkflowMethod";

pub struct Workflow {
    pub name: String,
    pub handler: String,
    pub result: Option<Hint>,
    pub signals: Vec<(String, String)>,
    pub updates: Vec<(String, String)>,
    pub validators: Vec<(String, String)>,
    pub queries: Vec<(String, String)>,
    pub abandoned: Vec<(&'static str, String)>,
}

impl Project {
    pub fn workflow(&self, class: &str) -> Result<Workflow> {
        if self.path(WORKFLOW_INTERFACE)?.is_none() {
            accept_locked_sdk(&self.directory)?;
        }
        accept_sdk(self)?;
        let lineage = self.lineage(class)?;
        if lineage.is_empty() {
            return Err(Error::Project(format!("The class {class} has no source in the project. {}", INSTALL.text())));
        }
        self.accept_parents(class)?;
        accept_loadable(self, &lineage)?;
        let missing = |reason: &str| Error::Project(format!("The class {class} has no {reason}."));
        let interface = lineage
            .iter()
            .find(|class| attribute([&class.attributes], "Temporal\\Workflow\\WorkflowInterface").is_some())
            .ok_or_else(|| missing("workflow interface. Give a class with the attribute #[Temporal\\Workflow\\WorkflowInterface]"))?;
        let mut workflow = Workflow {
            name: String::new(),
            handler: String::new(),
            result: None,
            signals: vec![],
            updates: vec![],
            validators: vec![],
            queries: vec![],
            abandoned: vec![],
        };
        let methods = || lineage.iter().flat_map(|class| &class.methods);
        let declaration = |name: &str| methods().find(|method| method.name.eq_ignore_ascii_case(name));
        let mut handlers: Vec<String> = vec![];
        let mut skipped = None;
        for method in methods() {
            let named = |kind: &str, argument: &str| -> Result<Option<Option<String>>> {
                attribute([&method.attributes], kind).map(|attribute| self.attribute_text(attribute, argument, class)).transpose()
            };
            let message = |name: Option<String>| (name.unwrap_or_else(|| method.name.clone()), method.name.clone());
            if let Some(name) = named("Temporal\\Workflow\\WorkflowMethod", "name")? {
                let declared = declaration(&method.name).unwrap_or(method);
                if declared.is_static || !declared.is_public {
                    skipped.get_or_insert((declared.name.clone(), if declared.is_static { "static" } else { "not public" }));
                } else {
                    if !handlers.iter().any(|handler| handler.eq_ignore_ascii_case(&declared.name)) {
                        handlers.push(declared.name.clone());
                    }
                    workflow.name = name.unwrap_or_else(|| short_name(&interface.name).into());
                    workflow.handler = method.name.clone();
                    workflow.result = match named("Temporal\\Workflow\\ReturnType", "name")?.flatten() {
                        Some(name) => Some(Hint::Name(name)),
                        None => method.result.clone(),
                    };
                }
            }
            if let Some(name) = named("Temporal\\Workflow\\SignalMethod", "name")? {
                workflow.signals.push(message(name));
                workflow.abandoned.extend(abandons(method, "SignalMethod").then(|| ("signal", workflow.signals[workflow.signals.len() - 1].0.clone())));
            }
            if let Some(name) = named("Temporal\\Workflow\\UpdateMethod", "name")? {
                workflow.updates.push(message(name));
                workflow.abandoned.extend(abandons(method, "UpdateMethod").then(|| ("update", workflow.updates[workflow.updates.len() - 1].0.clone())));
            }
            if let Some(name) = named("Temporal\\Workflow\\UpdateValidatorMethod", "forUpdate")? {
                workflow.validators.push(message(name));
            }
            if let Some(name) = named("Temporal\\Workflow\\QueryMethod", "name")? {
                workflow.queries.push(message(name));
            }
        }
        if handlers.len() > 1 {
            return Err(Error::Project(format!(
                "The class {class} has #[WorkflowMethod] on {} methods: {}. The SDK accepts one workflow method in a class. Keep #[WorkflowMethod] on one method.",
                handlers.len(),
                handlers.join(", ")
            )));
        }
        if workflow.handler.is_empty()
            && let Some((name, reason)) = skipped
        {
            return Err(Error::Project(format!(
                "The SDK cannot start the class {class}, because the workflow method {name} is {reason}. Make {name} a public method that is not static."
            )));
        }
        if workflow.handler.is_empty() {
            return Err(missing("workflow method. Give a class with a method that has the attribute #[Temporal\\Workflow\\WorkflowMethod]"));
        }

        Ok(workflow)
    }
}

impl Workflow {
    pub(super) fn declared(&self, kind: &str) -> &[(String, String)] {
        match kind {
            "signal" => &self.signals,
            "update" => &self.updates,
            _ => &self.queries,
        }
    }

    pub fn messages<'a>(&'a self, registrations: &'a [Registration], kind: &str, given: impl IntoIterator<Item = &'a String>) -> Vec<&'a str> {
        let registered = || registrations.iter().filter(|registration| registration.kind == kind);
        let takes_each = registered().any(|registration| registration.name.is_none());
        let mut names: Vec<&str> = self.declared(kind).iter().map(|(name, _)| name.as_str()).collect();
        for name in registered().filter_map(|registration| registration.name.as_ref()).chain(given.into_iter().filter(|_| takes_each)) {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }

        names
    }
}

fn abandons(method: &Function, kind: &str) -> bool {
    let attribute = attribute([&method.attributes], &format!("Temporal\\Workflow\\{kind}"));
    let policy = attribute.and_then(|attribute| argument(&attribute.arguments, 1, "unfinishedPolicy"));

    policy.is_some_and(|policy| matches!(&policy.node, Node::ClassConstant { name, .. } if name == "Abandon"))
}

pub fn is_dynamic_start(method: &Function) -> bool {
    let attribute = attribute([&method.attributes], WORKFLOW_METHOD);

    attribute.is_some_and(|attribute| argument(&attribute.arguments, 1, "dynamic").is_some_and(|dynamic| matches!(dynamic.node, Node::Bool(true))))
}
