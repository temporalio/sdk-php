use super::origins::{Origin, Origins, Search};
use crate::ast::{Argument, Expr, Item, Kind, Node, Shape, Statement};
use crate::compiler::base;
use crate::php::facts;
use crate::types::{Environment, expressions, statements};
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(super) enum Target<'e> {
    Variable(&'e str),
    Property { class: &'e str, name: &'e str },
}

const KEEP_THE_ELEMENTS: [&str; 5] = ["array_pop", "array_shift", "end", "next", "reset"];

impl Search<'_, '_> {
    pub(super) fn variable(&self, name: &str, environment: &Rc<Environment>) -> Origins {
        let function = &environment.function;
        self.once(format!("{name} of {:p}", Rc::as_ptr(function)), || {
            let written = self.written(&function.body, environment, Target::Variable(name));
            if let Some(position) = function.parameters.iter().position(|parameter| parameter.name == name) {
                return written.join(self.parameter(position, environment));
            }
            let is_shared = function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == name);
            match &environment.parent {
                Some(parent) if is_shared => written.join(self.variable(name, parent)),
                _ => written.or_open(),
            }
        })
    }

    pub(super) fn written(&self, body: &[Statement], environment: &Rc<Environment>, target: Target) -> Origins {
        let mut result = Origins::default();
        for statement in statements(body) {
            result = result.join(self.written_by(statement, environment, target));
            for expression in expressions(statement) {
                result = result.join(self.written_in(expression, environment, target));
            }
        }

        result
    }

    fn written_by(&self, statement: &Statement, environment: &Rc<Environment>, target: Target) -> Origins {
        match &statement.kind {
            Kind::Foreach { array, key, value, .. } => {
                let elements = || self.item(self.of(array, environment), None);
                let keys = || self.keys(self.of(array, environment));
                let element = self.stored(value, target, environment, &elements);
                key.iter().map(|key| self.stored(key, target, environment, &keys)).fold(element, Origins::join)
            }
            Kind::Try { catches, .. } if catches.iter().any(|catch| matches!(target, Target::Variable(name) if catch.variable.as_deref() == Some(name))) => {
                Origins::open()
            }
            Kind::Unsupported(_) => Origins::open(),
            _ => Origins::default(),
        }
    }

    fn written_in(&self, expression: &Expr, environment: &Rc<Environment>, target: Target) -> Origins {
        let is_target = |changed: &Expr| self.matches(base(changed), target, environment);
        match &expression.node {
            Node::Assign(left, right) => self.stored(left, target, environment, &|| self.of(right, environment)),
            Node::Compound(_, changed, _) | Node::Increment { target: changed, .. } | Node::Reference { variable: changed, .. } if is_target(changed) => {
                Origins::open()
            }
            Node::Function { name, fallback, arguments } => {
                let name = fallback.as_deref().unwrap_or(name).to_ascii_lowercase();
                let changes = |(position, argument): (usize, &Argument)| facts(&name).writes(position) && is_target(&argument.value);
                let is_changed = arguments.iter().enumerate().any(changes) && !KEEP_THE_ELEMENTS.contains(&name.as_str());
                if is_changed { Origins::open() } else { Origins::default() }
            }
            Node::Closure(function) => {
                let is_shared = |name: &str| function.uses.iter().any(|item| item.name == name && item.by_reference);
                match target {
                    Target::Variable(name) if !is_shared(name) => Origins::default(),
                    _ => self.written(&function.body, &environment.child(function), target),
                }
            }
            _ => Origins::default(),
        }
    }

    fn stored(&self, left: &Expr, target: Target, environment: &Rc<Environment>, value: &dyn Fn() -> Origins) -> Origins {
        if self.matches(left, target, environment) {
            return value();
        }
        match &left.node {
            Node::Index { array, key } => self.stored(array, target, environment, &|| {
                let key = match key.as_deref().and_then(|key| self.key(key, environment)) {
                    Some(key) => Node::String(key),
                    None => Node::Unsupported("array key"),
                };
                value().each(|Origin { value, environment }| {
                    let item = Item { key: Some(Expr { at: left.at.clone(), node: key.clone() }), value: value.clone() };
                    Origins::one(Expr { at: left.at.clone(), node: Node::Array(vec![Some(item)]) }, environment)
                })
            }),
            Node::Array(items) => {
                let mut result = Origins::default();
                for (position, item) in items.iter().enumerate() {
                    let Some(item) = item else { continue };
                    let key = item.key.as_ref().map_or_else(|| Some(position.to_string()), |key| self.key(key, environment));
                    result = result.join(self.stored(&item.value, target, environment, &|| self.item(value(), key.as_deref())));
                }
                result
            }
            _ => Origins::default(),
        }
    }

    fn matches(&self, expression: &Expr, target: Target, environment: &Rc<Environment>) -> bool {
        match (target, &expression.node) {
            (Target::Variable(name), Node::Variable(other)) => name == other,
            (Target::Property { class, name }, Node::Property { owner, name: other, .. }) => {
                name == other && self.class_of(owner, environment).is_none_or(|owner| self.are_related(&owner, class))
            }
            _ => false,
        }
    }

    fn are_related(&self, left: &str, right: &str) -> bool {
        let is_a = |left: &str, right: &str| self.types.project.is_a(left, right).unwrap_or(true);

        is_a(left, right) || is_a(right, left)
    }
}
