use super::comparison::{comparison, equal};
use super::guesses::Question;
use super::{Compiler, Continuation, NULL, OPAQUE, unsupported};
use crate::ast::{Arm, At, Expr, Node, Operator};
use crate::error::Result;
use crate::routine::{Frame, Place};
use crate::tla;
use crate::types::{Kind, Type};
use indexmap::IndexSet;
use serde_json::Value;
use std::rc::Rc;

type Subject<'a> = (&'a Expr, &'a Type, &'a dyn Fn(&str) -> String);

pub(super) enum Level {
    Pure(String, String),
    Choice(Place, String),
}

#[derive(Default)]
pub struct BackingValues {
    pub values: IndexSet<Value>,
    pub others: bool,
}

impl<'a> Compiler<'a> {
    pub(super) fn logical(&mut self, left: &Expr, right: &Expr, is_and: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        match self.types.absent_test(left, &frame.environment)? {
            Some(truth) if truth != is_and => return Ok(tla::boolean(truth).into()),
            Some(_) => return self.truth(right, frame),
            None => {}
        }
        if !self.changes(right, frame) && (self.pure || !self.has_unknown([right], frame)?) {
            let (left, right) = (self.truth(left, frame)?, self.truth(right, frame)?);
            return Ok(format!("({left} {} {right})", if is_and { "/\\" } else { "\\/" }));
        }
        let condition = self.truth(left, frame)?;
        let throws = self.types.of(right, &frame.environment)?.kind == Kind::Never;
        let mut evaluated = |compiler: &mut Self| if throws { compiler.expression(right, frame) } else { compiler.truth(right, frame) };
        let mut skipped = |_: &mut Self| Ok(tla::boolean(!is_and).into());

        if is_and { self.choose(&condition, &mut evaluated, &mut skipped, frame, at) } else { self.choose(&condition, &mut skipped, &mut evaluated, frame, at) }
    }

    pub(crate) fn choose(
        &mut self,
        condition: &str,
        then: Continuation<'_, 'a>,
        otherwise: Continuation<'_, 'a>,
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        let (result, end) = self.open_choice(condition, then, frame, at)?;
        let value = otherwise(self)?;

        self.close_choice(&result, &end, &value, at)
    }

    pub(super) fn open_choice(&mut self, condition: &str, then: Continuation<'_, 'a>, frame: &Rc<Frame>, at: &At) -> Result<(Place, String)> {
        self.writable(at)?;
        let result = self.slot(frame, "t");
        let (first, second, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.branch(condition, &first, &second, &first, at)?;
        let value = then(self)?;
        self.store(&result, &value, at)?;
        self.jump(&end, &second, at)?;

        Ok((result, end))
    }

    pub(super) fn close_choice(&mut self, result: &Place, end: &str, value: &str, at: &At) -> Result<String> {
        self.store(result, value, at)?;
        self.jump(end, end, at)?;

        Ok(self.load(result))
    }

    pub(super) fn coalesce(&mut self, left: &Expr, right: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let tested = self.types.of(left, &frame.environment)?;
        if tested.is_opaque() && !tested.tells_null() {
            let unknown = self.opaque(&[left], frame)?;
            if !self.changes(right, frame) {
                return Ok(self.coalesced(left, right, frame).unwrap_or(unknown));
            }
            let normal = self.normal_value(left, frame).and_then(|value| comparison(Operator::NotIdentical, &value, NULL));
            let text = format!("{} !== null", self.operand_text(left));
            let test = self.guess(&Question { text, parts: vec![left], normal, lasts: true }, frame, at)?;
            return self.choose(
                &test,
                &mut |compiler| Ok(compiler.normal_value(left, frame).unwrap_or(OPAQUE.into())),
                &mut |compiler| compiler.expression(right, frame),
                frame,
                at,
            );
        }
        let value = self.quiet(left, frame)?;

        self.otherwise(value, right, frame, at)
    }

    pub(super) fn otherwise(&mut self, value: String, right: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if !self.changes(right, frame) {
            return Ok(format!("(IF {value} /= Null THEN {value} ELSE {})", self.expression(right, frame)?));
        }

        let place = self.slot(frame, "value");
        self.store(&place, &value, at)?;
        let test = format!("{} /= Null", self.load(&place));

        self.choose(&test, &mut |compiler| Ok(compiler.load(&place)), &mut |compiler| compiler.expression(right, frame), frame, at)
    }

    pub(super) fn isset(&mut self, expressions: &[Expr], frame: &Rc<Frame>) -> Result<String> {
        if let [first, _, ..] = expressions
            && self.has_unknown(expressions, frame)?
        {
            let part = |items: &[Expr]| Expr { at: first.at.clone(), node: Node::Isset(items.to_vec()) };
            return self.logical(&part(&expressions[..1]), &part(&expressions[1..]), true, frame, &first.at);
        }
        let mut conditions = vec![];
        for expression in expressions {
            if expressions.len() > 1 && self.changes(expression, frame) {
                return unsupported(&expression.at, "change in isset()");
            }
            if self.types.of(expression, &frame.environment)?.is_opaque() {
                self.quiet(expression, frame)?;
                let normal = self.normal_value(expression, frame).and_then(|value| comparison(Operator::NotIdentical, &value, NULL));
                let text = format!("isset({})", self.source_text(expression));
                return self.guess(&Question { text, parts: vec![expression], normal, lasts: true }, frame, &expression.at);
            }
            conditions.push(format!("({} /= Null)", self.quiet(expression, frame)?));
        }

        Ok(format!("({})", conditions.join(" /\\ ")))
    }

    pub(super) fn ternary(&mut self, condition: &Expr, then: &Expr, otherwise: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
        match self.types.absent_test(condition, &frame.environment)? {
            Some(true) => return self.expression(then, frame),
            Some(false) => return self.expression(otherwise, frame),
            None => {}
        }
        let condition = self.truth(condition, frame)?;
        if !self.changes(then, frame) && !self.changes(otherwise, frame) {
            let (then, otherwise) = (self.expression(then, frame)?, self.expression(otherwise, frame)?);
            return Ok(format!("(IF {condition} THEN {then} ELSE {otherwise})"));
        }

        self.choose(&condition, &mut |compiler| compiler.expression(then, frame), &mut |compiler| compiler.expression(otherwise, frame), frame, at)
    }

    pub(super) fn choice(&mut self, subject: &Expr, arms: &[Arm], default: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let kind = self.expression_type(subject, &frame.environment)?;
        if matches!(subject.node, Node::Bool(true)) {
            return self.arms((subject, &kind, &|_| tla::boolean(true).into()), arms, default, frame, at);
        }
        if self.pure {
            let value = self.expression(subject, frame)?;
            return self.arms((subject, &kind, &|_| value.clone()), arms, default, frame, at);
        }
        let place = self.subject(subject, frame, at)?;

        self.arms((subject, &kind, &|state| place.read(state)), arms, default, frame, at)
    }

    pub(super) fn arms(&mut self, (subject, kind, value): Subject, arms: &[Arm], default: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let is_true = matches!(subject.node, Node::Bool(true));
        let mut levels = vec![];
        for arm in arms {
            let mut remaining = arm.conditions.as_slice();
            let asks = !self.pure && (kind.is_opaque() || self.has_unknown(remaining, frame)?);
            while !remaining.is_empty() {
                let length = if asks { 1 } else { usize::MAX };
                let length =
                    length.min(remaining.iter().skip(1).position(|condition| self.changes(condition, frame)).map_or(remaining.len(), |index| index + 1));
                let (part, later) = remaining.split_at(length);
                remaining = later;
                let mut conditions = vec![];
                for condition in part {
                    if is_true && self.types.absent_test(condition, &frame.environment)? == Some(false) {
                        continue;
                    }
                    let other_kind = self.types.of(condition, &frame.environment)?;
                    if is_true && other_kind.is_bool() {
                        conditions.push(self.truth(condition, frame)?);
                        continue;
                    }
                    let other = self.expression(condition, frame)?;
                    conditions.push(if kind.is_opaque() || other_kind.is_opaque() {
                        let text = format!("{} === {}", self.operand_text(subject), self.operand_text(condition));
                        let known = value(&self.state());
                        let normal = self.known_operand(condition, frame).and_then(|other| comparison(Operator::Identical, &known, &other));
                        self.guess(&Question { text, parts: vec![subject, condition], normal, lasts: true }, frame, &condition.at)?
                    } else {
                        equal(&value(&self.state()), kind, &other, &other_kind, &condition.at)?
                    });
                }
                if conditions.is_empty() {
                    continue;
                }
                let test = format!("({})", conditions.join(" \\/ "));
                levels.push(match self.pure {
                    true => Level::Pure(test, self.expression(&arm.body, frame)?),
                    false => {
                        let (result, end) = self.open_choice(&test, &mut |compiler| compiler.expression(&arm.body, frame), frame, at)?;
                        Level::Choice(result, end)
                    }
                });
            }
        }
        let mut value = match default {
            Some(default) => self.expression(default, frame)?,
            None => {
                let message = match kind.kind == Kind::Enum || kind.is_opaque() {
                    true => OPAQUE.to_string(),
                    false => format!("Unhandled({})", value(&self.state())),
                };
                self.raise("UnhandledMatchError", message, frame, at)?
            }
        };
        for level in levels.into_iter().rev() {
            value = match level {
                Level::Pure(test, then) => format!("(IF {test} THEN {then} ELSE {value})"),
                Level::Choice(result, end) => self.close_choice(&result, &end, &value, at)?,
            };
        }

        Ok(value)
    }
}
