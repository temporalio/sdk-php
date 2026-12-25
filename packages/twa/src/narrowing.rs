use crate::ast::{Catch, Expr, Function, Kind, Node, Operator, Shape, Statement};
use crate::compiler::falls_through;

pub fn tested_class(function: &Function, receiver: &Expr) -> Option<String> {
    let Node::Variable(name) = &receiver.node else { return None };
    let search = Search { receiver, name };

    if search.is_referenced(&function.body) { None } else { search.body(&function.body, None).flatten() }
}

struct Search<'a> {
    receiver: &'a Expr,
    name: &'a str,
}

type Class = Option<String>;

impl Search<'_> {
    fn body(&self, body: &[Statement], mut known: Class) -> Option<Class> {
        for statement in body {
            if let Some(found) = self.statement(statement, &known) {
                return Some(found);
            }
            if self.writes(statement) {
                known = None;
            }
            if let Kind::If { clauses, otherwise } = &statement.kind
                && let [(condition, clause)] = clauses.as_slice()
                && otherwise.is_empty()
                && !falls_through(clause)
            {
                known = self.fact(condition, false).or(known);
            }
        }

        None
    }

    fn statement(&self, statement: &Statement, known: &Class) -> Option<Class> {
        let is_loop = matches!(statement.kind, Kind::For { .. } | Kind::Foreach { .. } | Kind::DoWhile { .. });
        let known = if is_loop && self.writes(statement) { &None } else { known };
        match &statement.kind {
            Kind::If { clauses, otherwise } => {
                let mut known = known.clone();
                for (condition, clause) in clauses {
                    let inside = self.fact(condition, true).or_else(|| known.clone());
                    if let Some(found) = self.expression(condition, &known).or_else(|| self.body(clause, inside)) {
                        return Some(found);
                    }
                    known = self.fact(condition, false).or(known);
                }
                self.body(otherwise, known)
            }
            Kind::For { init, conditions, advance, body } => {
                let inside = conditions.last().and_then(|condition| self.fact(condition, true)).filter(|_| !self.writes(statement));
                let outside = init.iter().chain(conditions).chain(advance).find_map(|expression| self.expression(expression, known));
                outside.or_else(|| self.body(body, inside.or_else(|| known.clone())))
            }
            Kind::Try { body, catches, finally } => self
                .body(body, known.clone())
                .or_else(|| catches.iter().find_map(|catch| self.body(&catch.body, if self.catches(catch) { None } else { known.clone() })))
                .or_else(|| finally.iter().find_map(|body| self.body(body, None))),
            _ => {
                let outside = statement.expressions().into_iter().find_map(|expression| self.expression(expression, known));
                outside.or_else(|| statement.bodies().into_iter().find_map(|body| self.body(body, known.clone())))
            }
        }
    }

    fn expression(&self, expression: &Expr, known: &Class) -> Option<Class> {
        if std::ptr::eq(expression, self.receiver) {
            return Some(known.clone());
        }
        let after = |condition: &Expr, truth: bool| self.fact(condition, truth).or_else(|| known.clone());
        match &expression.node {
            Node::Binary(operator @ (Operator::And | Operator::Or), left, right) => {
                self.expression(left, known).or_else(|| self.expression(right, &after(left, *operator == Operator::And)))
            }
            Node::Ternary { condition, then, otherwise } => self
                .expression(condition, known)
                .or_else(|| self.expression(then, &after(condition, true)))
                .or_else(|| self.expression(otherwise, &after(condition, false))),
            Node::Match { subject, arms, default } if matches!(subject.node, Node::Bool(true)) => arms
                .iter()
                .find_map(|arm| {
                    let inside = if let [condition] = arm.conditions.as_slice() { after(condition, true) } else { known.clone() };
                    arm.conditions.iter().find_map(|condition| self.expression(condition, known)).or_else(|| self.expression(&arm.body, &inside))
                })
                .or_else(|| default.as_ref().and_then(|default| self.expression(default, known))),
            Node::Closure(function) if function.parameters.iter().all(|parameter| parameter.name != self.name) => {
                let is_copy = function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == self.name);
                self.body(&function.body, if is_copy { known.clone() } else { None })
            }
            _ => expression.children().into_iter().find_map(|child| self.expression(child, known)),
        }
    }

    fn fact(&self, condition: &Expr, truth: bool) -> Class {
        match &condition.node {
            Node::InstanceOf(value, class) if truth && self.is_same(value) => Some(class.clone()),
            Node::Not(inner) => self.fact(inner, !truth),
            Node::Binary(operator, left, right) if *operator == if truth { Operator::And } else { Operator::Or } => {
                self.fact(right, truth).or_else(|| self.fact(left, truth))
            }
            _ => None,
        }
    }

    fn is_same(&self, value: &Expr) -> bool {
        matches!(&value.node, Node::Variable(name) if name == self.name)
    }

    fn catches(&self, catch: &Catch) -> bool {
        catch.variable.as_deref() == Some(self.name)
    }

    fn writes(&self, statement: &Statement) -> bool {
        let mut found = false;
        statement.walk(&mut |inner| {
            found |= match &inner.kind {
                Kind::Try { catches, .. } => catches.iter().any(|catch| self.catches(catch)),
                Kind::Foreach { key, value, .. } => key.iter().chain([&**value]).any(|target| self.is_named_in(target)),
                Kind::Unset(values) => values.iter().any(|value| self.is_same(value)),
                _ => false,
            };
        });

        found
            || statement.any(&mut |node| match node {
                Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => self.is_named_in(target),
                _ => false,
            })
    }

    fn is_named_in(&self, target: &Expr) -> bool {
        self.is_same(target) || matches!(target.node, Node::Array(_)) && target.children().into_iter().any(|child| self.is_named_in(child))
    }

    fn is_referenced(&self, body: &[Statement]) -> bool {
        body.iter().any(|statement| {
            statement.any(&mut |node| matches!(node, Node::Closure(function) if function.refers(self.name) || self.is_referenced(&function.body)))
        })
    }
}
