use super::invalid::contains;
use super::references::referenced_variable;
use super::source::{text, variable};
use super::{Lowering, NOT_UTF8};
use crate::ast::{Case, Cast, Catch, Expr, Kind, Node, Statement};
use mago_span::HasSpan;
use mago_syntax::cst::{self};
use std::rc::Rc;

const REFERENCE_LOOP: &str =
    "foreach by reference that is not over a local array, or with a body that uses this array, or without unset() of the variable directly after the loop";

impl Lowering<'_> {
    pub(super) fn statements(&self, statements: &[cst::Statement]) -> Vec<Statement> {
        let mut result = vec![];
        let mut remaining = statements;
        while let [statement, following @ ..] = remaining {
            remaining = following;
            if let [cst::Statement::Unset(unset), rest @ ..] = following
                && let Some(rewritten) = self.reference_loop(statement, unset)
            {
                result.push(rewritten);
                remaining = rest;
                continue;
            }
            result.push(self.statement(statement));
        }

        crate::jump::structured(result)
    }

    pub(super) fn statement(&self, statement: &cst::Statement) -> Statement {
        if let Some(offset) = self.invalid.iter().copied().find(|offset| contains(&statement.span(), *offset)) {
            return Statement { at: self.at_offset(offset), kind: Kind::Unsupported(NOT_UTF8) };
        }
        let kind = match statement {
            cst::Statement::Expression(statement) => crate::prelude::statement(self.expression(statement.expression)),
            cst::Statement::Return(statement) => Kind::Return(statement.value.map(|value| self.expression(value))),
            cst::Statement::Block(block) => Kind::Block(self.statements(block.statements.as_slice())),
            cst::Statement::If(statement) => self.condition(statement),
            cst::Statement::While(statement) => Kind::For {
                init: vec![],
                conditions: vec![self.expression(statement.condition)],
                advance: vec![],
                body: self.statements(statement.body.statements()),
            },
            cst::Statement::For(statement) => Kind::For {
                init: self.all(statement.initializations.iter()),
                conditions: self.all(statement.conditions.iter()),
                advance: self.all(statement.increments.iter()),
                body: self.statements(statement.body.statements()),
            },
            cst::Statement::Foreach(statement) if referenced_variable(statement.target.value()).is_some() => Kind::Unsupported(REFERENCE_LOOP),
            cst::Statement::Foreach(statement) => {
                let (key, value) = match &statement.target {
                    cst::ForeachTarget::Value(target) => (None, target.value),
                    cst::ForeachTarget::KeyValue(target) => (Some(self.expression(target.key)), target.value),
                };
                Kind::Foreach {
                    array: self.expression(statement.expression),
                    key,
                    value: Box::new(self.expression(value)),
                    body: self.statements(statement.body.statements()),
                }
            }
            cst::Statement::Break(statement) => Kind::Break(level(statement.level)),
            cst::Statement::Continue(statement) => Kind::Continue(level(statement.level)),
            cst::Statement::Try(statement) => Kind::Try {
                body: {
                    self.tries.update(|tries| tries + 1);
                    let body = self.statements(statement.block.statements.as_slice());
                    self.tries.update(|tries| tries - 1);
                    body
                },
                catches: statement.catch_clauses.iter().map(|clause| self.catch(clause)).collect(),
                finally: statement.finally_clause.as_ref().map(|clause| Rc::new(self.statements(clause.block.statements.as_slice()))),
            },
            cst::Statement::Switch(statement) => {
                let cases = match &statement.body {
                    cst::SwitchBody::BraceDelimited(body) => &body.cases,
                    cst::SwitchBody::ColonDelimited(body) => &body.cases,
                };
                Kind::Switch { subject: self.expression(statement.expression), cases: cases.iter().map(|case| self.case(case)).collect() }
            }
            cst::Statement::Unset(statement) => Kind::Unset(self.all(statement.values.iter())),
            cst::Statement::Noop(_) => Kind::Nothing,
            cst::Statement::DoWhile(statement) => {
                Kind::DoWhile { body: self.statements(std::slice::from_ref(statement.statement)), condition: self.expression(statement.condition) }
            }
            cst::Statement::Static(statement) => self.static_variables(statement),
            cst::Statement::Goto(statement) => Kind::Goto(text(statement.label.value)),
            cst::Statement::Label(statement) => Kind::Label(text(statement.name.value)),
            cst::Statement::Global(_) => Kind::Unsupported("global variable"),
            cst::Statement::Echo(statement) => Kind::Block(statement.values.iter().map(|value| self.printed(value)).collect()),
            _ => Kind::Unsupported("statement"),
        };

        Statement { at: self.at(statement), kind }
    }

    pub(super) fn condition(&self, statement: &cst::If) -> Kind {
        let mut clauses = vec![(self.expression(statement.condition), self.statements(statement.body.statements()))];
        let otherwise = match &statement.body {
            cst::IfBody::Statement(body) => {
                for clause in body.else_if_clauses.iter() {
                    clauses.push((self.expression(clause.condition), self.statements(std::slice::from_ref(clause.statement))));
                }
                body.else_clause.as_ref().map(|clause| self.statements(std::slice::from_ref(clause.statement)))
            }
            cst::IfBody::ColonDelimited(body) => {
                for clause in body.else_if_clauses.iter() {
                    clauses.push((self.expression(clause.condition), self.statements(clause.statements.as_slice())));
                }
                body.else_clause.as_ref().map(|clause| self.statements(clause.statements.as_slice()))
            }
        };

        Kind::If { clauses, otherwise: otherwise.unwrap_or_default() }
    }

    pub(super) fn catch(&self, clause: &cst::TryCatchClause) -> Catch {
        let mut classes = vec![];
        self.caught(&clause.hint, &mut classes);

        Catch {
            at: self.at(clause),
            classes,
            variable: clause.variable.as_ref().map(|item| variable(item.name)),
            body: self.statements(clause.block.statements.as_slice()),
        }
    }

    fn caught(&self, hint: &cst::Hint, classes: &mut Vec<String>) {
        match hint {
            cst::Hint::Identifier(identifier) => classes.push(self.class_name(identifier)),
            cst::Hint::Union(union) => {
                self.caught(union.left, classes);
                self.caught(union.right, classes);
            }
            _ => {}
        }
    }

    pub(super) fn case(&self, case: &cst::SwitchCase) -> Case {
        match case {
            cst::SwitchCase::Expression(item) => {
                Case { at: self.at(item), condition: Some(self.expression(item.expression)), body: self.statements(item.statements.as_slice()) }
            }
            cst::SwitchCase::Default(item) => Case { at: self.at(item), condition: None, body: self.statements(item.statements.as_slice()) },
        }
    }

    fn printed(&self, value: &cst::Expression) -> Statement {
        let node = Node::Cast(Cast::String, self.boxed(value));

        Statement { at: self.at(value), kind: Kind::Expression(Expr { at: self.at(value), node }) }
    }
}

fn level(expression: Option<&cst::Expression>) -> usize {
    match expression {
        Some(cst::Expression::Literal(cst::Literal::Integer(integer))) => integer.value.unwrap_or(1) as usize,
        _ => 1,
    }
}
