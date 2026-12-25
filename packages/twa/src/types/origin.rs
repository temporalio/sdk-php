use super::environment::Environment;
use super::kind::Kind;
use super::syntax::{single_assignment, single_return};
use super::{TIME_CLASSES, Types, UNTYPED};
use crate::ast::{Argument, Expr, Hint, Node};
use crate::error::{Action, DECLARE_RETURN, INSTALL, NO_RESULT, Result, UNTYPED_RESULT};
use crate::php::{facts, is_php_data};
use crate::project::{is_built_in, short_name};
use crate::types::shape::Type;
use std::rc::Rc;

pub(super) const UNTYPED_CHILD: &str = "newUntypedChildWorkflowStub";
const UNKNOWN_CHILD_NAME: &str = "the model does not know the name of the child workflow";
const ORIGIN_DEPTH: usize = 8;

impl<'a> Types<'a> {
    pub fn unknown_origin(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<(String, Action<'static>)> {
        Ok(self.origin(expression, environment, ORIGIN_DEPTH)?.unwrap_or_else(|| ("on a value that the model does not know".into(), Action::None)))
    }

    pub fn opaque_source(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<(String, Action<'static>)>> {
        let mut parts = vec![];
        expression.walk(&mut |part| parts.push(part));
        for part in parts {
            if self.of(part, environment)?.is_opaque()
                && let Some(found) = self.origin(part, environment, ORIGIN_DEPTH)?
            {
                return Ok(Some(found));
            }
        }

        Ok(None)
    }

    fn origin(&self, expression: &Expr, environment: &Rc<Environment>, depth: usize) -> Result<Option<(String, Action<'static>)>> {
        let source = "has no source in the project";
        Ok(match &expression.node {
            _ if depth == 0 => None,
            Node::Variable(name) => match single_assignment(&environment.function, name) {
                Some(value) => self.origin(value, environment, depth - 1)?,
                None => None,
            },
            Node::Method { owner, name, arguments } => {
                let holder = self.of(owner, environment)?;
                match holder.class.as_deref().filter(|_| !self.is_unknown(&holder).unwrap_or(true)) {
                    Some(UNTYPED) => self.origin(owner, environment, depth - 1)?.or_else(|| {
                        let reason = format!("{UNTYPED}->{name}(): the model does not know the class of the object");
                        Some((reason, Action::None))
                    }),
                    Some(class) if is_php_data(class) => {
                        Some((format!("{}->{name}(): a method of PHP with a result that the model does not know", short_name(class)), Action::None))
                    }
                    Some(class) if self.project.find(class)?.is_none() && !TIME_CLASSES.contains(&class) && !is_built_in(class) => {
                        Some((format!("{}->{name}(): the class {class} {source}", short_name(class)), INSTALL))
                    }
                    Some(class) => Some(self.returned_origin(format!("{}->{name}()", short_name(class)), class, name, arguments, environment, depth)?),
                    None => self.origin(owner, environment, depth - 1)?,
                }
            }
            Node::StaticMethod { class, name, arguments } => {
                let class = self.static_class(class, environment)?;
                if is_php_data(&class) && !TIME_CLASSES.contains(&class.as_str()) {
                    let reason = format!("{}::{name}(): a method of PHP with a result that the model does not know", short_name(&class));
                    return Ok(Some((reason, Action::None)));
                }
                if self.project.find(&class)?.is_none() {
                    return Ok(Some((format!("{}::{name}(): the class {class} {source}", short_name(&class)), INSTALL)));
                }
                Some(self.returned_origin(format!("{}::{name}()", short_name(&class)), &class, name, arguments, environment, depth)?)
            }
            Node::Function { name, fallback, .. } => {
                let name = fallback.as_deref().unwrap_or(name);
                if facts(name).is_known() {
                    Some((format!("{name}(): a PHP function with a result that the model does not know"), Action::None))
                } else {
                    Some((format!("{name}(): the project and its installed packages do not define the function {name}()"), INSTALL))
                }
            }
            Node::Yield(Some(_)) if let Some(name) = self.untyped_operation(expression, environment)? => {
                Some((format!("the result of {name}, which has no declared type"), UNTYPED_RESULT))
            }
            Node::Yield(Some(_)) if let Some(name) = self.operation_name(expression, environment)? => {
                Some((format!("the result of {name}, for which the tool has no value"), NO_RESULT))
            }
            Node::Interpolated(_) | Node::Binary(..) | Node::Cast(..) => {
                for part in expression.children() {
                    if let Some(found) = self.origin(part, environment, depth - 1)? {
                        return Ok(Some(found));
                    }
                }
                None
            }
            _ => None,
        })
    }

    fn returned_origin(
        &self,
        call: String,
        class: &str,
        name: &str,
        arguments: &[Argument],
        environment: &Rc<Environment>,
        depth: usize,
    ) -> Result<(String, Action<'static>)> {
        let Some(method) = self.resolved_method(class, name, environment)? else {
            return Ok((format!("{call}: the model does not know the result of the method {class}::{name}()"), Action::None));
        };
        if name == UNTYPED_CHILD {
            return Ok((format!("{call}: {UNKNOWN_CHILD_NAME}"), Action::None));
        }
        let label = format!("{call}: the method {class}::{name}()");
        if let Some(missing) = self.missing_class(method.result.as_ref())? {
            return Ok((format!("{label} returns {missing}, a class that has no source in the project"), INSTALL));
        }
        if let Some(value) = single_return(&method)
            && let Ok(called) = self.call(class, &method, arguments, environment)
            && let Some((inner, action)) = self.origin(value, &called, depth - 1)?
        {
            return Ok((format!("{label} returns the value of {inner}"), action));
        }
        if method.result.is_none() {
            return Ok((format!("{label} has no return type"), DECLARE_RETURN));
        }

        Ok((format!("{label} returns a value that the model does not know"), Action::None))
    }

    fn missing_class(&self, hint: Option<&Hint>) -> Result<Option<String>> {
        Ok(match hint {
            Some(Hint::Name(name) | Hint::Generic(name, _)) if name.contains('\\') => self.project.find(name)?.is_none().then(|| name.clone()),
            Some(Hint::Nullable(inner)) => self.missing_class(Some(inner))?,
            Some(Hint::Union(members)) => {
                let mut missing = None;
                for member in members {
                    missing = missing.or(self.missing_class(Some(member))?);
                }
                missing
            }
            _ => None,
        })
    }

    pub fn untyped_operation(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<String>> {
        let Some(name) = self.operation_name(expression, environment)? else { return Ok(None) };
        let result = self.of(expression, environment)?;

        Ok((result.is_untyped() && !self.unvalued.borrow().contains(&name)).then_some(name))
    }

    pub fn operation_name(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<String>> {
        match &expression.node {
            Node::Variable(name) => match single_assignment(&environment.function, name) {
                Some(value) => self.operation_name(value, environment),
                None => Ok(None),
            },
            Node::Yield(Some(value)) => {
                let promise = self.of(value, environment)?;
                Ok(promise.class.filter(|_| matches!(promise.kind, Kind::Promise | Kind::Scope)))
            }
            _ => Ok(None),
        }
    }

    pub(crate) fn returned_operation(&self, callback: Option<&Expr>, environment: &Rc<Environment>) -> Result<Option<String>> {
        let callback = callback.map(|callback| self.of(callback, environment)).transpose()?;
        let Some(closure) = callback.as_ref().and_then(Type::closure) else { return Ok(None) };

        single_return(&closure.function).map_or(Ok(None), |value| self.operation_name(value, closure))
    }
}
