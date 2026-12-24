use super::Names;
use super::origins::{Origin, Origins, Search};
use crate::ast::{Expr, Node, Operator, Part};
use crate::types::{Environment, WORKFLOW, argument};
use std::rc::Rc;

const MOST_JOINED: usize = 32;
const UNTYPED_CHILD: &str = "newUntypedChildWorkflowStub";

impl Search<'_, '_> {
    pub(super) fn texts(&self, name: &Expr, environment: &Rc<Environment>) -> Names {
        if is_joined(name) {
            return self.joined(name, environment);
        }

        self.all(self.of(name, environment), |Origin { value, environment }| self.text(value, environment))
    }

    pub(super) fn child_names(&self, stub: &Expr, environment: &Rc<Environment>) -> Names {
        self.all(self.of(stub, environment), |Origin { value, environment }| match &value.node {
            Node::StaticMethod { class, name, arguments } if class == WORKFLOW && name == UNTYPED_CHILD => {
                let name = argument(arguments, 0, "type").and_then(|name| super::of(self.types, name, environment).ok());
                name.unwrap_or_else(Names::open)
            }
            _ => Names::open(),
        })
    }

    fn all(&self, origins: Origins, names: impl Fn(&Origin) -> Names) -> Names {
        let start = Names { is_open: origins.is_open, ..Names::default() };

        origins.found.iter().map(names).fold(start, |mut all, names| {
            all.known.extend(names.known);
            all.is_open |= names.is_open;
            all
        })
    }

    fn text(&self, value: &Expr, environment: &Rc<Environment>) -> Names {
        if let Ok(text) = self.types.project.text(value, environment.constant_scope(value)) {
            return Names::one(text);
        }

        if is_joined(value) { self.joined(value, environment) } else { Names::open() }
    }

    fn joined(&self, value: &Expr, environment: &Rc<Environment>) -> Names {
        let key = format!("text {:?} {:?}", value.at.file, value.at.span);
        if !self.active.borrow_mut().insert(key.clone()) {
            return Names::open();
        }
        let names = joined(self.parts(value, environment));
        self.active.borrow_mut().remove(&key);

        names
    }

    fn parts(&self, value: &Expr, environment: &Rc<Environment>) -> Vec<Names> {
        match &value.node {
            Node::Interpolated(parts) => {
                let part = |part: &Part| match part {
                    Part::Text(text) => Names::one(text.clone()),
                    Part::Value(value) => self.texts(value, environment),
                };
                parts.iter().map(part).collect()
            }
            Node::Binary(Operator::Concat, left, right) => vec![self.texts(left, environment), self.texts(right, environment)],
            _ => vec![Names::open()],
        }
    }
}

fn is_joined(value: &Expr) -> bool {
    matches!(value.node, Node::Interpolated(_) | Node::Binary(Operator::Concat, ..))
}

fn joined(parts: Vec<Names>) -> Names {
    let start = Names::one(String::new());

    parts.into_iter().fold(start, |start, part| {
        if start.known.len() * part.known.len() > MOST_JOINED {
            return Names::open();
        }
        let known = start.known.iter().flat_map(|start| part.known.iter().map(move |end| format!("{start}{end}"))).collect();
        Names { known, is_open: start.is_open || part.is_open, is_constant: false }
    })
}
