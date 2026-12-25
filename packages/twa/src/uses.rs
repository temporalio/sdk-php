use crate::ast::{Expr, Function, Kind, Node, Shape, Statement};
use crate::compiler::base;

struct Uses<'e> {
    name: &'e str,
    count: usize,
    peak: usize,
    left: usize,
}

pub fn is_read_once(function: &Function, name: &str) -> bool {
    let is_parameter = function.parameters.iter().any(|parameter| parameter.name == name);
    let is_captured = !is_parameter && (function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == name));
    let mut uses = Uses { name, count: 0, peak: 0, left: 0 };
    uses.statements(&function.body);

    !is_captured && uses.peak < 2
}

impl Uses<'_> {
    fn names(&self, expression: &Expr) -> bool {
        matches!(&expression.node, Node::Variable(name) if name == self.name)
    }

    fn set(&mut self, count: usize) {
        self.count = count;
        self.peak = self.peak.max(count);
    }

    fn expression(&mut self, expression: &Expr, is_result_used: bool) {
        match &expression.node {
            Node::Variable(_) if self.names(expression) => self.set(self.count + 1),
            Node::Assign(target, value) if self.names(target) => {
                self.expression(value, true);
                self.set(usize::from(is_result_used));
            }
            Node::Assign(target, value) if self.names(base(target)) => self.expression(value, true),
            Node::Ternary { condition, then, otherwise } => {
                self.expression(condition, true);
                let start = self.count;
                self.expression(then, true);
                let end = std::mem::replace(&mut self.count, start);
                self.expression(otherwise, true);
                self.count = self.count.max(end);
            }
            _ => expression.children().into_iter().for_each(|child| self.expression(child, true)),
        }
    }

    fn expressions<'e>(&mut self, expressions: impl IntoIterator<Item = &'e Expr>) {
        expressions.into_iter().for_each(|expression| self.expression(expression, false));
    }

    fn repeated(&mut self, round: &mut dyn FnMut(&mut Self)) {
        for _ in 0..2 {
            let start = self.count;
            round(self);
            self.count = self.count.max(start).max(self.left);
        }
    }

    fn statements(&mut self, statements: &[Statement]) {
        statements.iter().for_each(|statement| self.statement(statement));
    }

    fn statement(&mut self, statement: &Statement) {
        match &statement.kind {
            Kind::If { clauses, otherwise } => {
                let mut end = 0;
                for (condition, body) in clauses {
                    self.expression(condition, false);
                    let start = self.count;
                    self.statements(body);
                    end = end.max(self.count);
                    self.count = start;
                }
                self.statements(otherwise);
                self.count = self.count.max(end);
            }
            Kind::For { init, conditions, advance, body } => {
                self.expressions(init);
                self.repeated(&mut |uses| {
                    uses.expressions(conditions);
                    uses.statements(body);
                    uses.count = uses.count.max(uses.left);
                    uses.expressions(advance);
                });
                self.expressions(conditions);
            }
            Kind::DoWhile { body, condition } => self.repeated(&mut |uses| {
                uses.statements(body);
                uses.count = uses.count.max(uses.left);
                uses.expression(condition, false);
            }),
            Kind::Foreach { array, value, body, .. } => {
                self.expression(array, false);
                self.repeated(&mut |uses| {
                    match uses.names(value) {
                        true => uses.count = 0,
                        false => uses.expression(value, true),
                    }
                    uses.statements(body);
                });
            }
            Kind::Switch { subject, cases } => {
                self.expression(subject, false);
                let mut end = 0;
                for case in cases {
                    self.expressions(&case.condition);
                    let start = self.count;
                    self.count = start.max(end);
                    self.statements(&case.body);
                    end = self.count;
                    self.count = start;
                }
                self.count = self.count.max(end).max(self.left);
            }
            Kind::Try { body, catches, finally } => {
                let outer = std::mem::replace(&mut self.peak, self.count);
                self.statements(body);
                let (mut end, thrown) = (self.count, self.peak);
                for catch in catches {
                    self.count = thrown;
                    self.statements(&catch.body);
                    end = end.max(self.count);
                }
                self.count = end;
                if let Some(finally) = finally {
                    self.count = self.peak;
                    self.statements(finally);
                }
                self.peak = self.peak.max(outer);
            }
            Kind::Return(value) => {
                self.expressions(value);
                self.count = 0;
            }
            Kind::Expression(Expr { node: Node::Throw(value), .. }) => {
                self.expression(value, true);
                self.count = 0;
            }
            Kind::Break(_) | Kind::Continue(_) => {
                self.left = self.left.max(self.count);
                self.count = 0;
            }
            Kind::Goto(_) | Kind::Label(_) => self.peak = 2,
            Kind::Block(body) => self.statements(body),
            Kind::Expression(value) => self.expression(value, false),
            Kind::Unset(values) => self.expressions(values),
            Kind::Nothing | Kind::Unsupported(_) => {}
        }
    }
}
