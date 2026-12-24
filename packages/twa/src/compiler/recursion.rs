use super::Compiler;
use crate::ast::Function;
use crate::routine::{Frame, Link};
use std::rc::Rc;

impl Compiler<'_> {
    pub(super) fn running_entry(&self, class: &str, method: &Rc<Function>, frame: &Rc<Frame>) -> Option<String> {
        let mut root = frame;
        while let Some(parent) = root.parent.as_ref().filter(|_| root.link == Link::Call) {
            root = parent;
        }
        let environment = &root.environment;
        let is_running = root.link == Link::None && Rc::ptr_eq(&environment.function, method) && environment.class == class;

        (is_running && method.parameters.is_empty()).then(|| self.routines[root.routine].entry.clone())
    }
}
