use super::Compiler;
use crate::ast::{Expr, Node, Operator};
use crate::error::Result;
use crate::types::{Environment, Kind, PROMISE, Type, WORKFLOW};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(crate) fn expression_type(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Type> {
        let result = self.types.of(expression, environment);
        if let Node::Binary(
            Operator::Equal
            | Operator::NotEqual
            | Operator::Identical
            | Operator::NotIdentical
            | Operator::Less
            | Operator::LessOrEqual
            | Operator::Greater
            | Operator::GreaterOrEqual,
            left,
            right,
        ) = &expression.node
            && result.as_ref().is_ok_and(Type::is_opaque)
            && is_time(&self.types.of(left, environment)?)
            && is_time(&self.types.of(right, environment)?)
        {
            return Ok(Kind::Bool.into());
        }
        if result.is_ok() {
            if !self.replay {
                return result;
            }
            let effect = |node: &Node| matches!(node, Node::StaticMethod { class, name, .. } if class == WORKFLOW && name == "sideEffect");
            let yielded = |node: &Node| matches!(node, Node::Yield(Some(value)) if effect(&value.node));
            return match &expression.node {
                node if effect(node) => Ok(Type::promise(Kind::Mixed)),
                node if yielded(node) => Ok(Kind::Mixed.into()),
                Node::Assign(_, value) if yielded(&value.node) => Ok(Kind::Mixed.into()),
                Node::Variable(name) => {
                    let mut assigned = |node: &Node| {
                        matches!(node, Node::Assign(target, value)
                        if matches!(&target.node, Node::Variable(other) if other == name) && yielded(&value.node))
                    };
                    if environment.function.body.iter().any(|statement| statement.any(&mut assigned)) { Ok(Kind::Mixed.into()) } else { result }
                }
                _ => result,
            };
        }
        match &expression.node {
            Node::Method { owner, name, .. } if result.is_err() && matches!(name.as_str(), "then" | "otherwise" | "always") => {
                if self.expression_type(owner, environment)?.kind == Kind::Promise { Ok(Kind::Promise.into()) } else { result }
            }
            Node::StaticMethod { class, name, arguments } if class == PROMISE => {
                if name == "reject" {
                    return Ok(Kind::Promise.into());
                }
                let Some(first) = arguments.first() else { return result };
                let element = self.expression_type(&first.value, environment)?.element_or_mixed().element_or_mixed();
                match name.as_str() {
                    "all" | "some" => Ok(Type::promise(Type::list(Some(element)))),
                    "any" | "race" => Ok(Type::promise(element)),
                    _ => result,
                }
            }
            Node::Array(items) => {
                let mut element = Type::from(Kind::Never);
                for item in items.iter().flatten() {
                    element = element.join(self.expression_type(&item.value, environment)?);
                }
                Ok(Type::list(Some(element)))
            }
            Node::Yield(Some(value)) => {
                let promise = self.expression_type(value, environment)?;
                if promise.kind == Kind::Promise { Ok(promise.element_or_mixed()) } else { result }
            }
            Node::Binary(
                Operator::Equal
                | Operator::NotEqual
                | Operator::Identical
                | Operator::NotIdentical
                | Operator::Less
                | Operator::LessOrEqual
                | Operator::Greater
                | Operator::GreaterOrEqual,
                left,
                right,
            ) if self.expression_type(left, environment)?.kind == Kind::Int && self.expression_type(right, environment)?.kind == Kind::Int => {
                Ok(Kind::Bool.into())
            }
            _ => result,
        }
    }

    pub(crate) fn promise(&self, value: String, kind: &Type) -> String {
        match kind.kind {
            Kind::Scope => format!("{}.scopes[{value}.scope].promise", self.state()),
            Kind::Ambiguous => format!("(IF \"scope\" \\in DOMAIN {value} THEN {}.scopes[{value}.scope].promise ELSE {value}.promise)", self.state()),
            Kind::Deferred => format!("{value}.deferred"),
            _ => format!("{value}.promise"),
        }
    }
}

pub(super) fn is_time(kind: &Type) -> bool {
    kind.kind == Kind::Opaque && kind.class.as_deref() == Some("DateTimeInterface")
}

pub(super) fn is_literal(expression: &Expr) -> bool {
    matches!(expression.node, Node::Null | Node::Bool(_) | Node::Int(_) | Node::String(_))
}
