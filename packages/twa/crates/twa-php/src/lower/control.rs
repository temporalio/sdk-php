use super::Builder;
use super::jump::Control;
use crate::language::Operator;
use mago_syntax::cst::{Conditional, Expression, If, IfBody, Literal, Match, MatchArm, Statement, Switch, SwitchBody, SwitchCase};
use twa_ir::graph::{BlockId, Line, Operand, Register};

type Arm<'s, 'a> = (Option<&'s Expression<'a>>, &'s [Statement<'a>]);

impl Builder<'_, '_> {
    pub fn if_statement(&mut self, statement: &If) {
        let end = self.block();
        for (condition, body) in arms(statement) {
            let Some(condition) = condition else {
                self.statements(body);
                break;
            };
            let line = self.unit.line(condition);
            let (then, next) = (self.block(), self.block());
            self.test(condition, then, next);
            self.start(then);
            self.statements(body);
            self.jump(end, line);
            self.start(next);
        }
        self.jump_into(end, self.unit.line(statement));
    }

    pub fn switch(&mut self, statement: &Switch) {
        let line = self.unit.line(statement);
        let cases = match &statement.body {
            SwitchBody::BraceDelimited(body) => body.cases.as_slice(),
            SwitchBody::ColonDelimited(body) => body.cases.as_slice(),
        };
        let subject = self.expression(statement.expression);
        let exit = self.block();
        let bodies: Vec<_> = cases.iter().map(|_| self.block()).collect();
        let mut default = exit;
        for (case, body) in cases.iter().zip(&bodies) {
            match case {
                SwitchCase::Default(_) => default = *body,
                SwitchCase::Expression(case) => {
                    let line = self.unit.line(case);
                    let value = self.expression(case.expression);
                    let test = self.compute(Operator::Equal, vec![subject.clone(), value], line);
                    let next = self.block();
                    self.branch(test, *body, next, line);
                    self.start(next);
                }
            }
        }
        self.jump(default, line);
        self.controls.push(Control::Switch { exit });
        for (case, body) in cases.iter().zip(&bodies) {
            self.jump_into(*body, line);
            self.statements(match case {
                SwitchCase::Default(case) => case.statements.as_slice(),
                SwitchCase::Expression(case) => case.statements.as_slice(),
            });
        }
        self.controls.pop();
        self.jump_into(exit, line);
    }

    pub fn match_expression(&mut self, expression: &Match) -> Operand {
        let line = self.unit.line(expression);
        let subject = self.expression(expression.expression);
        let subject = self.frozen(subject, line);
        let (end, default, result) = (self.block(), self.block(), self.register());
        let mut fallback = None;
        let mut bodies = vec![];
        for arm in expression.arms.iter() {
            match arm {
                MatchArm::Default(arm) => fallback = Some(arm.expression),
                MatchArm::Expression(arm) => {
                    let body = self.block();
                    bodies.push((body, arm.expression));
                    for condition in arm.conditions.iter() {
                        self.match_condition(&subject, condition, body);
                    }
                }
            }
        }
        self.jump_into(default, line);
        match fallback {
            Some(value) => self.finish_arm(value, result, end),
            None => {
                self.compute(Operator::Unmatched, vec![subject], line);
                self.jump(end, line);
            }
        }
        for (body, value) in bodies {
            self.start(body);
            self.finish_arm(value, result, end);
        }
        self.start(end);

        Operand::Register(result)
    }

    fn match_condition(&mut self, subject: &Operand, condition: &Expression, body: BlockId) {
        let line = self.unit.line(condition);
        let value = self.expression(condition);
        let test = self.compute(Operator::Identical, vec![subject.clone(), value], line);
        let next = self.block();
        self.branch(test, body, next, line);
        self.start(next);
    }

    fn finish_arm(&mut self, value: &Expression, result: Register, end: BlockId) {
        let line = self.unit.line(value);
        let value = self.expression(value);
        self.copy_into(result, value, line);
        self.jump(end, line);
    }

    pub fn conditional(&mut self, expression: &Conditional) -> Operand {
        let line = self.unit.line(expression);
        let (then, otherwise, end, result) = (self.block(), self.block(), self.block(), self.register());
        match expression.then {
            Some(value) => {
                self.test(expression.condition, then, otherwise);
                self.start(then);
                self.finish_arm(value, result, end);
            }
            None => {
                let condition = self.expression(expression.condition);
                let condition = self.frozen(condition, line);
                let test = self.truth(condition.clone(), line);
                self.branch(test, then, otherwise, line);
                self.start(then);
                self.copy_into(result, condition, line);
                self.jump(end, line);
            }
        }
        self.start(otherwise);
        self.finish_arm(expression.r#else, result, end);
        self.start(end);

        Operand::Register(result)
    }

    pub fn jump_out(&mut self, level: Option<&Expression>, is_break: bool, line: Line) {
        let word = if is_break { "break" } else { "continue" };
        let levels = match level {
            None => 1,
            Some(Expression::Literal(Literal::Integer(integer))) => integer.value.unwrap_or(0) as usize,
            Some(_) => return self.unit.fatal(line, format!("'{word}' operator with non-integer operand is no longer supported")),
        };
        if levels == 0 {
            return self.unit.fatal(line, format!("'{word}' operator accepts only positive integers"));
        }
        self.leave_loop(levels, is_break, line);
    }
}

fn arms<'s, 'a>(statement: &'s If<'a>) -> Vec<Arm<'s, 'a>> {
    match &statement.body {
        IfBody::Statement(body) => {
            let first = (Some(statement.condition), std::slice::from_ref(body.statement));
            let middle = body.else_if_clauses.iter().map(|clause| (Some(clause.condition), std::slice::from_ref(clause.statement)));
            let last = body.else_clause.iter().map(|clause| (None, std::slice::from_ref(clause.statement)));
            std::iter::once(first).chain(middle).chain(last).collect()
        }
        IfBody::ColonDelimited(body) => {
            let first = (Some(statement.condition), body.statements.as_slice());
            let middle = body.else_if_clauses.iter().map(|clause| (Some(clause.condition), clause.statements.as_slice()));
            let last = body.else_clause.iter().map(|clause| (None, clause.statements.as_slice()));
            std::iter::once(first).chain(middle).chain(last).collect()
        }
    }
}
