use super::arithmetic::sums_integers;
use super::environment::Environment;
use super::expression::is_unknown_array;
use super::kind::Kind;
use super::shape::Type;
use super::syntax::{expressions, statements};
use super::{INTEGER_SORTS, Types, UNTYPED};
use crate::ast::{ClassKind, Expr, Kind as StatementKind, Node, Shape, Statement};
use crate::compiler::{base, is_write};
use crate::error::Result;
use crate::prelude::PRELUDE;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(super) enum Target<'a> {
    Variable(&'a str),
    Property(&'a str),
}

impl Target<'_> {
    pub(super) fn matches(self, expression: &Expr) -> bool {
        match (self, &expression.node) {
            (Self::Variable(name), Node::Variable(other)) => name == other,
            (Self::Property(name), Node::Property { owner, name: other, .. }) => {
                name == other && matches!(&owner.node, Node::Variable(owner) if owner == "this")
            }
            _ => false,
        }
    }
}

impl<'a> Types<'a> {
    pub fn variable(&self, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        if name == "this" {
            let is_enum = self.project.find(&environment.class)?.is_some_and(|class| class.kind == ClassKind::Enum);
            return Ok(Type::of_class(if is_enum { Kind::Enum } else { Kind::Object }, &environment.class));
        }
        if let Some(parent) = &environment.parent
            && environment.function.uses.iter().any(|item| item.name == name && item.by_reference)
        {
            return self.variable(name, parent);
        }
        if let Some(resolved) = environment.resolved.borrow().get(name) {
            return Ok(resolved.clone());
        }
        let key = format!("{:p}${name}", Rc::as_ptr(environment));
        if self.active.borrow().contains(&key) {
            return Ok(self.cycles.assumed(&key));
        }
        let (result, is_final) = self.cycles.settle(&key, || self.guarded(key.clone(), || self.infer(name, environment)))?;
        if is_final {
            environment.resolved.borrow_mut().insert(name.into(), result.clone());
        }

        Ok(result)
    }

    pub(super) fn static_variable(&self, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        let key = format!("static {:p}${name}", Rc::as_ptr(&environment.function));
        let (is_data, _) = self.guarded(key, || {
            for expression in statements(&environment.function.body).into_iter().flat_map(expressions) {
                if let Node::Assign(target, value) = &expression.node
                    && matches!(&base(target).node, Node::StaticVariable(other) if other == name)
                {
                    let assigned = self.of(value, environment)?;
                    if !assigned.is_plain() && !assigned.is(&[Kind::Never]) && !(assigned.kind == Kind::Array && assigned.element.is_none()) {
                        return Ok(Kind::Opaque.into());
                    }
                }
            }

            Ok(Type::opaque(UNTYPED))
        })?;

        Ok(is_data)
    }

    fn infer(&self, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        let function = &environment.function;
        let mut result = Type::from(Kind::Never);
        if let Some((position, parameter)) = function.parameters.iter().enumerate().find(|(_, parameter)| parameter.name == name) {
            result = match environment.parameters.get(name) {
                Some(result) => result.clone(),
                None => self.passed(parameter, position, environment)?,
            };
        }
        if let Some(parent) = &environment.parent
            && result.kind == Kind::Never
            && (function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == name))
        {
            result = self.variable(name, parent)?;
        }
        let assigned = self.assigned(&function.body, environment, Target::Variable(name))?;
        if result.kind == Kind::Mixed && assigned.kind != Kind::Never && function.parameters.is_empty() {
            return Ok(assigned);
        }

        let result = result.join(assigned);
        let is_sorted = |expression: &Expr| {
            matches!(&expression.node, Node::Assign(target, value) if matches!(&target.node, Node::Variable(other) if other == name)
                && matches!(&value.node, Node::StaticMethod { class, name, .. } if class == PRELUDE && INTEGER_SORTS.contains(&name.as_str())))
        };
        let is_exact = result.kind != Kind::Array || sums_integers(&result);

        Ok(if !is_exact && statements(&function.body).into_iter().flat_map(expressions).any(is_sorted) { Type::opaque("array") } else { result })
    }

    pub(super) fn assigned(&self, body: &[Statement], environment: &Rc<Environment>, target: Target) -> Result<Type> {
        let mut result = Type::from(Kind::Never);
        for statement in self.live(body, environment)? {
            match &statement.kind {
                StatementKind::Foreach { array, key, value, .. } if let Some(called) = self.listed(array, environment)? => {
                    let pair = crate::prelude::pair(key.as_ref(), value);
                    result = result.join(self.stored(&pair, target, environment, &|| Ok(self.returned(&called)?.element_or_mixed()))?);
                }
                StatementKind::Foreach { array, key, value, .. } => {
                    if key.as_ref().is_some_and(|key| target.matches(key)) {
                        let unknown = self.unknown_element(&self.of(array, environment)?)?;
                        result = result.join_written(unknown.map_or_else(|| Kind::Mixed.into(), |_| Type::opaque(UNTYPED)));
                    }
                    result = result.join_written(self.stored(value, target, environment, &|| {
                        let array = self.of(array, environment)?;
                        Ok(match array.kind {
                            _ if let Some(element) = self.unknown_element(&array)? => element,
                            Kind::Opaque => Type { decoded: array.is_held(), ..Kind::Opaque.into() },
                            Kind::Never => array,
                            Kind::Array if array.element.is_none() => Kind::Never.into(),
                            _ => array.element_or_mixed(),
                        })
                    })?);
                }
                StatementKind::Unset(values) => result = result.join_written(self.shortened(values.iter(), target)?),
                StatementKind::Try { catches, .. } => {
                    for catch in catches {
                        if matches!(target, Target::Variable(name) if catch.variable.as_deref() == Some(name)) {
                            let class = catch.classes.first().filter(|_| catch.classes.len() == 1).cloned();
                            result = result.join_written(Type { class, ..Kind::Throwable.into() });
                        }
                    }
                }
                _ => {}
            }
            for expression in expressions(statement) {
                result = result.join_written(self.assigned_in(expression, environment, target)?);
            }
        }

        Ok(result)
    }

    fn assigned_in(&self, expression: &Expr, environment: &Rc<Environment>, target: Target) -> Result<Type> {
        match &expression.node {
            Node::Closure(function) => {
                let shares = |name: &str| function.uses.iter().any(|item| item.name == name && item.by_reference);
                match target {
                    Target::Variable(name) if !shares(name) => Ok(Kind::Never.into()),
                    _ => self.assigned(&function.body, &environment.child(function), target),
                }
            }
            Node::Assign(left, right) => self.stored(left, target, environment, &|| self.of(right, environment)),
            Node::Compound(_, left, _) | Node::Increment { target: left, .. } => self.stored(left, target, environment, &|| self.of(expression, environment)),
            node if is_write(node) => match node {
                Node::Function { arguments, .. } => self.shortened(arguments.iter().map(|argument| &argument.value), target),
                _ => Ok(Kind::Never.into()),
            },
            _ => Ok(Kind::Never.into()),
        }
    }

    fn shortened<'b>(&self, mut arrays: impl Iterator<Item = &'b Expr>, target: Target) -> Result<Type> {
        Ok(if arrays.any(|array| target.matches(base(array))) { Type::list(None) } else { Kind::Never.into() })
    }

    pub(super) fn has_unknown_key<'b>(&self, keys: impl Iterator<Item = &'b Expr>, environment: &Rc<Environment>) -> Result<bool> {
        for key in keys {
            if self.of(key, environment)?.is_opaque() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    fn stored(&self, left: &Expr, target: Target, environment: &Rc<Environment>, value: &dyn Fn() -> Result<Type>) -> Result<Type> {
        if target.matches(left) {
            return value();
        }

        Ok(match &left.node {
            Node::Index { array, key } => {
                let element = self.stored(array, target, environment, value)?;
                match element.kind {
                    Kind::Never => element,
                    _ if is_unknown_array(&element) || self.has_unknown_key(key.as_deref().into_iter(), environment)? => Type::opaque("array"),
                    _ => Type::list(Some(element)),
                }
            }
            Node::Array(items) => {
                let mut result = Type::from(Kind::Never);
                for (position, item) in items.iter().enumerate().filter_map(|(position, item)| Some((position, item.as_ref()?))) {
                    result = result.join(self.stored(&item.value, target, environment, &|| match self.has_unknown_key(item.key.iter(), environment)? {
                        true => Ok(Kind::Opaque.into()),
                        false => Ok(value()?.at_key(item.key.as_ref(), position)),
                    })?);
                }
                result
            }
            _ => Kind::Never.into(),
        })
    }
}
