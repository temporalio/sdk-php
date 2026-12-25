use super::Types;
use super::environment::Environment;
use super::kind::Kind;
use crate::ast::{Expr, Kind as StatementKind, Node, Operator, Statement};
use crate::awaitable_test::{awaitable_test, names_awaitable};
use crate::compiler::falls_through;
use crate::error::Result;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub fn absent_test(&self, condition: &Expr, environment: &Rc<Environment>) -> Result<Option<bool>> {
        match &condition.node {
            Node::Not(inner) => Ok(self.absent_test(inner, environment)?.map(|truth| !truth)),
            Node::InstanceOf(value, class)
                if names_awaitable(class)
                    && matches!(value.node, Node::Variable(_))
                    && let Some(answer) = awaitable_test(&self.of(value, environment)?, class) =>
            {
                Ok(Some(answer))
            }
            Node::InstanceOf(value, class) if matches!(value.node, Node::Variable(_) | Node::Property { .. }) && !self.project.exists(class)? => {
                let kind = self.of(value, environment)?;
                let is_known = kind.is(&[Kind::Throwable, Kind::Object, Kind::Enum, Kind::Int, Kind::String, Kind::Bool, Kind::Array, Kind::Null]);
                for candidate in kind.class.iter().chain(&kind.classes) {
                    let has_class = kind.is(&[Kind::Throwable, Kind::Object, Kind::Enum]);
                    if has_class && (self.project.is_a(candidate, class)? || self.project.absent_link(candidate, class)?.is_some()) {
                        return Ok(None);
                    }
                }
                if kind.kind == Kind::Throwable {
                    self.absent_tests.borrow_mut().insert(class.clone());
                }
                Ok(is_known.then_some(false))
            }
            _ => Ok(None),
        }
    }

    pub(super) fn is_dead(&self, conditions: &[Expr], environment: &Rc<Environment>) -> Result<bool> {
        for condition in conditions {
            if self.absent_test(condition, environment)? != Some(false) {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn decided<'b>(&self, statement: &'b Statement, environment: &Rc<Environment>) -> Result<Option<&'b [Statement]>> {
        let StatementKind::If { clauses, otherwise } = &statement.kind else {
            return Ok(None);
        };
        for (condition, clause) in clauses {
            match self.absent_test(condition, environment)? {
                Some(false) => continue,
                Some(true) => return Ok(Some(clause)),
                None => return Ok(None),
            }
        }

        Ok(Some(otherwise))
    }

    pub fn ends(&self, statement: &Statement, environment: &Rc<Environment>) -> Result<bool> {
        Ok(self.decided(statement, environment)?.is_some_and(|body| !falls_through(body)))
    }

    pub(super) fn live<'b>(&self, body: &'b [Statement], environment: &Rc<Environment>) -> Result<Vec<&'b Statement>> {
        let mut result = vec![];
        for statement in body {
            result.push(statement);
            if let StatementKind::If { clauses, otherwise } = &statement.kind {
                let mut is_decided = false;
                for (condition, clause) in clauses {
                    match self.absent_test(condition, environment)? {
                        Some(false) => continue,
                        Some(true) => is_decided = true,
                        None => {}
                    }
                    result.extend(self.live(clause, environment)?);
                    if is_decided {
                        break;
                    }
                }
                if !is_decided {
                    result.extend(self.live(otherwise, environment)?);
                }
                if self.ends(statement, environment)? {
                    break;
                }
                continue;
            }
            for inner in statement.bodies() {
                result.extend(self.live(inner, environment)?);
            }
        }

        Ok(result)
    }

    pub fn class_test<'e>(&self, expression: &'e Expr, environment: &Rc<Environment>) -> Result<Option<(&'e Expr, String)>> {
        let Node::Binary(Operator::Identical | Operator::NotIdentical | Operator::Equal | Operator::NotEqual, left, right) = &expression.node else {
            return Ok(None);
        };
        for (tested, other) in [(left, right), (right, left)] {
            if let Node::ClassOf(value) = &tested.node
                && let Ok(class) = self.project.text(other, environment.constant_scope(other))
                && self.of(value, environment)?.kind == Kind::Throwable
            {
                return Ok(Some((value, class)));
            }
        }

        Ok(None)
    }
}
