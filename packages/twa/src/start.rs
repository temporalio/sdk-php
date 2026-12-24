use crate::ast::{Function, Hint, Parameter};
use crate::compiler::CONSTRUCTOR;
use crate::error::Result;
use crate::project::{Project, attribute};
use std::rc::Rc;

const WORKFLOW_INIT: &str = "Temporal\\Workflow\\WorkflowInit";

pub(crate) fn initializes(constructor: &Function) -> bool {
    attribute([&constructor.attributes], WORKFLOW_INIT).is_some()
}

impl Project {
    pub(crate) fn start_method(&self, class: &str) -> Result<Option<Rc<Function>>> {
        if let Some(known) = self.start_methods.borrow().get(class) {
            return Ok(Some(known.clone()));
        }
        let Some(handler) = self.method(class, &self.workflow(class)?.handler)? else { return Ok(None) };
        let constructor = self.method(class, CONSTRUCTOR)?.filter(|constructor| initializes(constructor));
        let method = match constructor.map(|constructor| undeclared(&handler, &constructor)) {
            Some(added) if !added.is_empty() => {
                let parameters = handler.parameters.iter().cloned().chain(added).collect();
                Rc::new(Function { parameters, ..(*handler).clone() })
            }
            _ => handler,
        };
        self.start_methods.borrow_mut().insert(class.into(), method.clone());

        Ok(Some(method))
    }
}

fn undeclared(handler: &Function, constructor: &Function) -> Vec<Parameter> {
    if handler.parameters.iter().any(|parameter| parameter.variadic) {
        return vec![];
    }
    let has_known_start_value = |parameter: &&Parameter| match &parameter.hint {
        Some(Hint::Name(name)) => !parameter.variadic && !["array", "callable", "float", "iterable", "mixed"].contains(&name.to_ascii_lowercase().as_str()),
        _ => false,
    };

    constructor.parameters.iter().skip(handler.parameters.len()).take_while(has_known_start_value).cloned().collect()
}
