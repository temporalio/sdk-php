use super::Reader;
use crate::flow::{Action, Check, Kind, Loop, Step, Value};
use mago_span::HasSpan;
use mago_syntax::cst::{
    Break, Continue, DoWhile, Expression, For, Foreach, ForeachTarget, Literal, Statement, While,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Loop,
    Switch,
}

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn while_loop(&mut self, repeat: &'arena While<'arena>) {
        let check = self.check([repeat.condition]);
        let kind = check.map_or(Kind::Endless, Kind::While);
        let body = self.repeated(repeat.body.statements());
        self.repeat(repeat, kind, body, vec![]);
    }

    pub(super) fn do_while_loop(&mut self, repeat: &'arena DoWhile<'arena>) {
        let body = self.repeated(std::slice::from_ref(repeat.statement));
        let check = self.check([repeat.condition]);
        let kind = check.map_or(Kind::Endless, Kind::DoWhile);
        self.repeat(repeat, kind, body, vec![]);
    }

    pub(super) fn for_loop(&mut self, repeat: &'arena For<'arena>) {
        for first in repeat.initializations.iter() {
            self.value(first);
        }
        let check = self.check(repeat.conditions.iter().copied());
        let kind = check.map_or(Kind::Endless, Kind::While);
        let body = self.repeated(repeat.body.statements());
        let next = self.branch(|reader| {
            for next in repeat.increments.iter() {
                reader.value(next);
            }
        });
        self.repeat(repeat, kind, body, next.0);
    }

    pub(super) fn foreach_loop(&mut self, repeat: &'arena Foreach<'arena>) {
        let items = self.raw(repeat.expression);
        let (steps, test) = self.branch(|reader| {
            reader.calls_at(repeat.expression);
            reader.ask(repeat.expression, true)
        });
        self.levels.push(Level::Loop);
        let (body, ()) = self.branch(|reader| {
            match &repeat.target {
                ForeachTarget::Value(target) => reader.assign(target.value, items.item()),
                ForeachTarget::KeyValue(target) => {
                    reader.assign(target.value, items.item());
                    reader.assign(target.key, Value::NotKnown);
                }
            }
            reader.statements(repeat.body.statements());
        });
        self.levels.pop();
        self.repeat(repeat, Kind::Each(Check { steps, test }), body, vec![]);
    }

    pub(super) fn leave(&mut self, jump: &'arena Break<'arena>) {
        self.step(jump, Action::Break(levels(jump.level)));
    }

    pub(super) fn go_on(&mut self, jump: &'arena Continue<'arena>) {
        let levels = levels(jump.level);
        let target = self.levels.iter().rev().nth(levels as usize - 1);
        let action = if target == Some(&Level::Switch) {
            Action::Break(levels)
        } else {
            Action::Continue(levels)
        };
        self.step(jump, action);
    }

    fn check(
        &mut self,
        conditions: impl IntoIterator<Item = &'arena Expression<'arena>>,
    ) -> Option<Check> {
        let mut conditions: Vec<_> = conditions.into_iter().collect();
        let last = conditions.pop()?;
        if conditions.is_empty() && is_always_true(last) {
            return None;
        }
        let (steps, test) = self.branch(|reader| {
            for condition in conditions {
                reader.value(condition);
            }
            reader.test(last, true)
        });
        Some(Check { steps, test })
    }

    fn repeated(&mut self, statements: &'arena [Statement<'arena>]) -> Vec<Step> {
        self.levels.push(Level::Loop);
        let body = self.block(statements);
        self.levels.pop();
        body
    }

    fn repeat(&mut self, at: &impl HasSpan, kind: Kind, body: Vec<Step>, next: Vec<Step>) {
        self.step(at, Action::Loop(Loop { kind, body, next }));
    }
}

fn is_always_true(condition: &Expression) -> bool {
    match condition.unparenthesized() {
        Expression::Literal(Literal::True(_)) => true,
        Expression::Literal(Literal::Integer(number)) => number.value != Some(0),
        _ => false,
    }
}

fn levels(level: Option<&Expression>) -> u32 {
    match level.map(Expression::unparenthesized) {
        Some(Expression::Literal(Literal::Integer(number))) => number.value.unwrap_or(1) as u32,
        _ => 1,
    }
}
