use super::Reader;
use crate::flow::{Check, Question, Test};
use mago_syntax::cst::{Binary, BinaryOperator, Construct, Expression, UnaryPrefixOperator};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn test(&mut self, condition: &'arena Expression<'arena>, answer: bool) -> Test {
        match condition.unparenthesized() {
            Expression::UnaryPrefix(unary)
                if matches!(unary.operator, UnaryPrefixOperator::Not(_)) =>
            {
                self.test(unary.operand, !answer)
            }
            Expression::Binary(binary) if is_and(&binary.operator) => {
                self.two(binary, answer, answer)
            }
            Expression::Binary(binary) if is_or(&binary.operator) => {
                self.two(binary, answer, !answer)
            }
            Expression::Binary(binary) if let Some((equal, is_equal)) = sign(&binary.operator) => {
                self.value(condition);
                let key = self.equality(binary.lhs, equal, binary.rhs);
                self.question(key, [binary.lhs, binary.rhs], answer == is_equal)
            }
            Expression::Construct(Construct::Isset(isset)) if isset.values.len() == 1 => {
                self.value(condition);
                self.is_null(isset.values.nodes[0], !answer)
            }
            Expression::Construct(Construct::Empty(empty)) => {
                self.value(condition);
                self.ask(empty.value, !answer)
            }
            Expression::Assignment(assignment) => {
                self.value(condition);
                self.ask(assignment.lhs, answer)
            }
            condition => {
                self.value(condition);
                self.ask(condition, answer)
            }
        }
    }

    fn two(&mut self, binary: &'arena Binary<'arena>, answer: bool, needs_both: bool) -> Test {
        let first = Box::new(self.test(binary.lhs, answer));
        let (steps, test) = self.branch(|reader| reader.test(binary.rhs, answer));
        let second = Box::new(Check { steps, test });
        if needs_both {
            Test::Both(first, second)
        } else {
            Test::Either(first, second)
        }
    }

    pub(super) fn ask(&self, expression: &'arena Expression<'arena>, answer: bool) -> Test {
        let key = self.body.text(expression.unparenthesized());
        self.question(key, [expression], answer)
    }

    pub(super) fn is_null(&self, expression: &'arena Expression<'arena>, answer: bool) -> Test {
        let key = format!("{} === null", self.operand(expression));
        self.question(key, [expression], answer)
    }

    pub(super) fn equality(
        &self,
        left: &'arena Expression<'arena>,
        equal: &str,
        right: &'arena Expression<'arena>,
    ) -> String {
        format!("{} {equal} {}", self.operand(left), self.operand(right))
    }

    fn operand(&self, expression: &'arena Expression<'arena>) -> String {
        match expression.unparenthesized() {
            Expression::Assignment(assignment) => self.body.text(assignment.lhs),
            _ => self.body.text(expression),
        }
    }

    pub(super) fn question<const N: usize>(
        &self,
        key: String,
        expressions: [&'arena Expression<'arena>; N],
        answer: bool,
    ) -> Test {
        let reads = self.reads(expressions);
        Test::Ask(Question { key, reads, answer })
    }
}

pub fn is_and(operator: &BinaryOperator) -> bool {
    matches!(operator, BinaryOperator::And(_) | BinaryOperator::LowAnd(_))
}

pub fn is_or(operator: &BinaryOperator) -> bool {
    matches!(operator, BinaryOperator::Or(_) | BinaryOperator::LowOr(_))
}

fn sign(operator: &BinaryOperator) -> Option<(&'static str, bool)> {
    match operator {
        BinaryOperator::Identical(_) => Some(("===", true)),
        BinaryOperator::NotIdentical(_) => Some(("===", false)),
        BinaryOperator::Equal(_) => Some(("==", true)),
        BinaryOperator::NotEqual(_) | BinaryOperator::AngledNotEqual(_) => Some(("==", false)),
        _ => None,
    }
}
