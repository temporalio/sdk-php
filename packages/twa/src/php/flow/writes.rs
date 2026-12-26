use super::names::Target;
use super::{REFERENCE, Reader};
use crate::flow::{Action, Element, Step, Value, Write};
use crate::php::types::atoms;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::union::TUnion;
use mago_syntax::cst::{ArrayElement, Assignment, AssignmentOperator, Expression};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn write(&mut self, target: Target, value: Value) {
        self.calls(target.calls);
        let line = target.line;
        let action = match target.name {
            Ok(name) => {
                self.forget_the_error(&name);
                let adds = target.adds;
                Action::Write(Write { name, value, adds })
            }
            Err(reason) => Action::NotKnown(reason),
        };
        self.steps.push(Step { line, action });
    }

    pub(super) fn assign(&mut self, target: &'arena Expression<'arena>, value: Value) {
        let elements = match target.unparenthesized() {
            Expression::Array(array) => &array.elements,
            Expression::List(list) => &list.elements,
            Expression::UnaryPrefix(unary) if unary.operator.is_reference() => {
                self.step(target, Action::NotKnown(REFERENCE));
                return self.assign(unary.operand, Value::NotKnown);
            }
            target => {
                let target = self.target(target);
                return self.write(target, value);
            }
        };
        for element in elements.iter() {
            match element {
                ArrayElement::KeyValue(pair) => {
                    self.value(pair.key);
                    self.assign(pair.value, value.clone().item());
                }
                ArrayElement::Value(element) => self.assign(element.value, value.clone().item()),
                ArrayElement::Variadic(_) | ArrayElement::Missing(_) => {}
            }
        }
    }

    pub(super) fn assignment(&mut self, assignment: &'arena Assignment<'arena>) -> Value {
        let Assignment { lhs, operator, rhs } = assignment;
        if matches!(
            lhs.unparenthesized(),
            Expression::Array(_) | Expression::List(_)
        ) {
            let value = self.value(rhs);
            self.assign(lhs, value.clone());
            return value;
        }
        let mut target = self.target(lhs);
        let before = target.value();
        match operator {
            AssignmentOperator::Assign(_) => {
                let value = self.value(rhs);
                self.write(target, value.clone());
                value
            }
            AssignmentOperator::Coalesce(_) => {
                let calls = target.calls.into_iter();
                let (writes, reads) = calls.partition(|site| self.sites.writes(*site));
                target.calls = writes;
                self.calls(reads);
                let test = self.is_null(lhs, false);
                let (otherwise, ()) = self.branch(|reader| {
                    let value = reader.value(rhs);
                    reader.write(target, value);
                });
                self.choice(lhs, test, vec![], otherwise);
                before
            }
            AssignmentOperator::Addition(_) => {
                let added = self.value(rhs);
                let value = self.sum(self.body.kind_of(assignment), before, added);
                self.write(target, value.clone());
                value
            }
            _ => {
                self.value(rhs);
                self.write(target, Value::Plain);
                Value::Plain
            }
        }
    }

    pub(super) fn sum(&self, kind: Option<&TUnion>, left: Value, right: Value) -> Value {
        let kinds = kind.map(atoms).unwrap_or_default();
        if kinds.iter().any(|kind| matches!(kind, TAtomic::Array(_))) {
            Value::List(vec![Element::Each(left), Element::Each(right)])
        } else if !kinds.is_empty() && kinds.iter().all(|kind| matches!(kind, TAtomic::Scalar(_))) {
            Value::Plain
        } else {
            Value::NotKnown
        }
    }
}
