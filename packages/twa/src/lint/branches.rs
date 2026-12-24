use super::arguments::assigned;
use super::body::{Call, Condition, Found, Receiver};
use super::file::Scan;
use mago_span::HasSpan;
use mago_syntax::cst;
use mago_syntax::walker::{self, Walker};
use std::collections::HashSet;

impl<'a> Scan<'a> {
    pub(super) fn guard<'arena>(
        &self,
        condition: &'arena cst::Expression<'arena>,
        found: &mut Found<'arena>,
        result: bool,
        walk: impl FnOnce(&mut Found<'arena>),
    ) {
        let test = self.inputs(condition, found, &mut HashSet::new());
        self.walk_expression(condition, found);
        let start = found.calls.len();
        walk(found);
        if !test.is_empty() && (result || found.calls.len() > start) {
            let mut branches = found.calls.split_off(start);
            if result {
                branches.push(Call::Effect)
            }
            found.calls.push(Call::Guard { test, branches, hit: self.replay_hit(condition) });
        }
    }
}

pub(super) fn switch_equal(left: &serde_json::Value, right: &serde_json::Value) -> bool {
    use serde_json::Value;
    fn truth(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(value) => *value,
            Value::String(text) => !text.is_empty() && text != "0",
            _ => value.as_f64() != Some(0.0),
        }
    }
    fn number(value: &Value) -> Option<f64> {
        value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())
    }
    match (left, right) {
        (Value::Bool(_), _) | (_, Value::Bool(_)) => truth(left) == truth(right),
        (Value::String(text), Value::Null) | (Value::Null, Value::String(text)) => text.is_empty(),
        (Value::Null, _) | (_, Value::Null) => truth(left) == truth(right),
        (Value::Number(a), Value::Number(b)) if a.is_i64() && b.is_i64() => a == b,
        _ => left == right || number(left).zip(number(right)).is_some_and(|(a, b)| a == b),
    }
}
impl Scan<'_> {
    pub(super) fn if_branches<'arena>(&self, item: &cst::If<'arena>, found: &mut Found<'arena>) {
        if !item.condition.unparenthesized().is_false() {
            return self.guard(item.condition, found, false, |found| self.walk_if_body(&item.body, found));
        }
        match &item.body {
            cst::IfBody::Statement(body) => {
                for clause in body.else_if_clauses.iter() {
                    self.walk_if_statement_body_else_if_clause(clause, found);
                }
                if let Some(clause) = &body.else_clause {
                    self.walk_if_statement_body_else_clause(clause, found);
                }
            }
            cst::IfBody::ColonDelimited(body) => {
                for clause in body.else_if_clauses.iter() {
                    self.walk_if_colon_delimited_body_else_if_clause(clause, found);
                }
                if let Some(clause) = &body.else_clause {
                    self.walk_if_colon_delimited_body_else_clause(clause, found);
                }
            }
        }
    }

    pub(super) fn match_arms<'arena>(&self, item: &cst::Match<'arena>, found: &mut Found<'arena>) {
        if matches!(self.receiver(item.expression, found), Some(Receiver::This)) {
            self.match_cases(item, found);
            return;
        }
        let Some(subject) = self.scalar(assigned(item.expression, found)) else {
            return self.guard(item.expression, found, found.result == Some(item.span().start.offset), |found| {
                for arm in item.arms.iter() {
                    self.walk_match_arm(arm, found);
                }
            });
        };
        let mut default = None;
        for (index, arm) in item.arms.iter().enumerate() {
            match arm {
                cst::MatchArm::Default(arm) => default = Some(arm.expression),
                cst::MatchArm::Expression(arm) => {
                    for (position, condition) in arm.conditions.iter().enumerate() {
                        let Some(value) = self.scalar(assigned(condition, found)) else {
                            return self.guard(condition, found, found.result == Some(item.span().start.offset), |found| {
                                for next in arm.conditions.iter().skip(position + 1) {
                                    self.walk_expression(next, found);
                                }
                                self.walk_expression(arm.expression, found);
                                for next in item.arms.iter().skip(index + 1) {
                                    self.walk_match_arm(next, found);
                                }
                                if let Some(value) = default {
                                    self.walk_expression(value, found);
                                }
                            });
                        };
                        if value == subject {
                            return self.walk_expression(arm.expression, found);
                        }
                    }
                }
            }
        }
        if let Some(value) = default {
            self.walk_expression(value, found)
        }
    }

    fn match_cases<'arena>(&self, item: &cst::Match<'arena>, found: &mut Found<'arena>) {
        let mut all = vec![];
        let mut branches = vec![];
        let mut default = None;
        for arm in item.arms.iter() {
            match arm {
                cst::MatchArm::Expression(arm) => {
                    let Some(cases) = arm.conditions.iter().map(|condition| self.case_name(condition)).collect::<Option<Vec<_>>>() else {
                        return walker::walk_match(self, item, found);
                    };
                    all.extend(cases.iter().cloned());
                    branches.push((cases, false, arm.expression));
                }
                cst::MatchArm::Default(arm) => default = Some(arm.expression),
            }
        }
        if let Some(expression) = default {
            branches.push((all, true, expression));
        }
        for (cases, default, expression) in branches {
            let mut branch = Found { values: found.values.clone(), ..Found::default() };
            self.walk_expression(expression, &mut branch);
            found.calls.push(Call::Branch { condition: Condition::Cases(cases, default), hits: branch.hits, calls: branch.calls });
        }
    }

    pub(super) fn switch_cases<'arena>(&self, item: &cst::Switch<'arena>, found: &mut Found<'arena>) {
        self.replayed(item.expression, found);
        for case in item.body.cases() {
            if let Some(expression) = case.expression() {
                self.replayed(expression, found);
            }
        }
        let Some(subject) = self.scalar(assigned(item.expression, found)) else { return walker::walk_switch(self, item, found) };
        let cases = item.body.cases();
        let mut start = cases.len();
        for (i, case) in cases.iter().enumerate() {
            let Some(expression) = case.expression() else {
                start = i;
                continue;
            };
            let Some(value) = self.scalar(assigned(expression, found)) else { return walker::walk_switch(self, item, found) };
            if switch_equal(&subject, &value) {
                start = i;
                break;
            }
        }
        for case in &cases[start..] {
            for statement in case.statements() {
                self.walk_statement(statement, found);
                if matches!(statement, cst::Statement::Break(_) | cst::Statement::Return(_) | cst::Statement::Continue(_))
                    || matches!(statement,cst::Statement::Expression(item) if matches!(item.expression.unparenthesized(),cst::Expression::Throw(_)))
                {
                    return;
                }
            }
        }
    }
}
