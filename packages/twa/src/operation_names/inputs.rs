use super::origins::{Origins, Search, literal};
use crate::ast::{Expr, Function, Node};
use crate::compiler::CONSTRUCTOR;
use crate::types::Environment;
use serde_json::Value;
use std::rc::Rc;

impl Search<'_, '_> {
    pub(super) fn given_input(&self, position: usize, environment: &Rc<Environment>) -> Option<Origins> {
        let values = self.inputs(&environment.function)?;
        if !self.types.takes_defaults() {
            return Some(self.of_the_type(position, environment));
        }
        let at = &environment.function.at;
        let given = values.iter().map(|values| match values.get(position) {
            Some(value) => Origins::one(literal(at, value), environment),
            None => Origins::open(),
        });

        Some(given.fold(Origins::default(), Origins::join).or_open())
    }

    fn of_the_type(&self, position: usize, environment: &Rc<Environment>) -> Origins {
        let name = environment.function.parameters[position].name.clone();
        let at = environment.function.at.clone();

        Origins::one(Expr { at, node: Node::Variable(name) }, environment)
    }

    fn inputs(&self, function: &Rc<Function>) -> Option<Vec<&[Value]>> {
        let types = self.types;
        let class = types.instance.borrow().clone();
        let workflow = types.project.workflow(&class).ok()?;
        let is_method = |name: &str| types.project.method(&class, name).ok().flatten().is_some_and(|method| Rc::ptr_eq(&method, function));
        let is_start = types.project.start_method(&class).ok().flatten().is_some_and(|start| Rc::ptr_eq(&start, function));
        if is_start || is_method(CONSTRUCTOR) || is_method(&workflow.handler) {
            return Some(types.options.arguments.tuples().into_iter().map(|(_, values)| values).collect());
        }
        for (messages, handlers) in [(&types.options.signals, &workflow.signals), (&types.options.updates, &workflow.updates)] {
            if let Some((name, _)) = handlers.iter().find(|(_, method)| is_method(method)) {
                return Some(messages.get(name).into_iter().flatten().map(Vec::as_slice).collect());
            }
        }

        workflow.queries.iter().any(|(_, method)| is_method(method)).then(Vec::new)
    }
}
