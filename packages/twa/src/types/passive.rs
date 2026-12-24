use super::call::call_key;
use super::environment::Environment;
use super::expression::is_unknown_array;
use super::function::is_described_function;
use super::kind::Kind;
use super::shape::Type;
use super::syntax::{expressions, statements};
use super::{CONTEXT, Types, UNTYPED};
use crate::ast::{Expr, Function, Kind as StatementKind, Node, Operator, Shape};
use crate::error::Result;
use crate::php::facts;
use std::collections::HashMap;
use std::rc::Rc;

const PROMISE_METHODS: [&str; 7] = ["then", "catch", "finally", "otherwise", "always", "done", "cancel"];

impl<'a> Types<'a> {
    pub(super) fn has_unknown_text(&self, kind: &Type) -> Result<bool> {
        match &kind.class {
            Some(class) if kind.kind == Kind::Object => self.is_passive(class, "__toString", &mut vec![]),
            _ => Ok(false),
        }
    }

    pub fn has_unknown_result(&self, owner: &Type, name: &str) -> Result<bool> {
        let is_of_promise = PROMISE_METHODS.iter().any(|method| method.eq_ignore_ascii_case(name));

        Ok(owner.kind == Kind::Ambiguous && !is_of_promise && self.is_passive_in(&owner.classes, name)?)
    }

    pub fn is_passive_in(&self, classes: &[String], name: &str) -> Result<bool> {
        for class in classes {
            if !self.is_passive(class, name, &mut vec![])? {
                return Ok(false);
            }
        }

        Ok(!classes.is_empty())
    }

    pub(super) fn is_passive(&self, class: &str, name: &str, seen: &mut Vec<String>) -> Result<bool> {
        match self.project.method(class, name)? {
            Some(method) => self.is_passive_method(class, &method, seen),
            None => Ok(false),
        }
    }

    fn is_passive_method(&self, class: &str, method: &Rc<Function>, seen: &mut Vec<String>) -> Result<bool> {
        let key = call_key(class, method);
        if seen.contains(&key) {
            return Ok(true);
        }
        seen.push(key);
        if method.is_abstract {
            return Ok(false);
        }
        let environment = Environment::new(class, method.scope.clone(), method.clone(), HashMap::new(), None);

        self.is_passive_body(&environment, seen)
    }

    pub(super) fn is_passive_body(&self, environment: &Rc<Environment>, seen: &mut Vec<String>) -> Result<bool> {
        let (class, method) = (&environment.class, &environment.function);
        let is_local = |target: &Expr| matches!(&target.node, Node::Variable(name) if !method.refers(name));
        let is_closure = method.shape != Shape::Method;
        let is_untyped = |kind: &Type| is_closure && (kind.kind == Kind::Mixed || kind.kind == Kind::Opaque && kind.class.as_deref() == Some(UNTYPED));
        let is_plain = |value: &Expr| self.of(value, environment).is_ok_and(|kind| kind.is_plain() || is_untyped(&kind));
        let is_comparable = |value: &Expr| self.of(value, environment).is_ok_and(|kind| kind.is_plain() || kind.is_opaque() || is_untyped(&kind));
        let is_array = |value: &Expr| self.of(value, environment).is_ok_and(|kind| kind.kind == Kind::Array || is_unknown_array(&kind) || is_untyped(&kind));
        let mut called = vec![];
        for statement in statements(&method.body) {
            let is_simple = match &statement.kind {
                StatementKind::Unsupported(_) | StatementKind::Unset(_) => false,
                StatementKind::Foreach { array, value, .. } => is_array(array) && is_local(value),
                StatementKind::Switch { subject, .. } => is_plain(subject),
                _ => true,
            };
            if !is_simple {
                return Ok(false);
            }
            for expression in expressions(statement) {
                let is_passive = match &expression.node {
                    Node::Method { owner, name, .. } if matches!(&owner.node, Node::Variable(owner) if owner == "this") => {
                        called.push(name.clone());
                        true
                    }
                    Node::Function { name, fallback, arguments } => {
                        let name = fallback.as_deref().unwrap_or(name);
                        is_described_function(name)
                            && name != "intdiv"
                            && arguments.iter().enumerate().all(|(position, argument)| {
                                let is_read = is_plain(&argument.value) || name == "count" && is_array(&argument.value);
                                is_read && (!facts(name).writes(position) || is_local(&argument.value))
                            })
                    }
                    Node::Assign(target, _) | Node::Increment { target, .. } => is_local(target),
                    Node::Compound(_, target, value) => is_local(target) && is_plain(target) && is_plain(value),
                    Node::Binary(Operator::And | Operator::Or | Operator::Coalesce | Operator::Identical | Operator::NotIdentical, ..) => true,
                    Node::Binary(Operator::Concat, left, right) => is_plain(left) && is_plain(right),
                    Node::Binary(Operator::Divide | Operator::Modulo, _, right) if !matches!(right.node, Node::Int(1..)) => false,
                    Node::Binary(_, left, right) => is_comparable(left) && is_comparable(right),
                    Node::Interpolated(_) | Node::Cast(crate::ast::Cast::String, _) => {
                        for value in expression.children().into_iter().filter(|value| !is_plain(value)) {
                            let Some(class) = self.of(value, environment)?.class.filter(|class| self.project.is_own(class)) else { return Ok(false) };
                            if !self.is_passive(&class, "__toString", seen)? {
                                return Ok(false);
                            }
                        }
                        true
                    }
                    Node::Cast(..) => expression.children().into_iter().all(is_plain),
                    Node::Index { array, .. } => is_array(array),
                    Node::Property { owner, name, .. } => {
                        self.of(expression, environment).is_ok() && self.hooked_read(&expression.at, owner, name, environment)?.is_none()
                    }
                    Node::Null
                    | Node::Bool(_)
                    | Node::Int(_)
                    | Node::String(_)
                    | Node::Array(_)
                    | Node::Variable(_)
                    | Node::ClassConstant { .. }
                    | Node::ClassOf(_)
                    | Node::InstanceOf(..)
                    | Node::Not(_)
                    | Node::Negate(_)
                    | Node::Ternary { .. }
                    | Node::Match { default: Some(_), .. } => true,
                    _ => false,
                };
                if !is_passive {
                    return Ok(false);
                }
            }
        }
        for name in called {
            let called = self.project.called_method(&method.at, &environment.scope, class, &name);
            if !called.is_ok_and(|called| self.is_passive_method(class, &called, seen).unwrap_or(false)) {
                return Ok(false);
            }
        }

        Ok(true)
    }

    pub fn is_context(&self, kind: &Type) -> bool {
        kind.kind == Kind::Opaque && kind.class.as_deref() == Some(CONTEXT)
    }
}
