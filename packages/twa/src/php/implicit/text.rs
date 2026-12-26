use super::magic::{TO_STRING, TO_STRING_TO_COMPARE};
use super::steps::{EXISTS_AND_READ, READ_AND_WRITE};
use crate::php::body::Body;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_syntax::cst::{
    Binary, BinaryOperator, CompositeString, Expression, StringPart, UnaryPrefix,
    UnaryPrefixOperator,
};

impl<'arena> Body<'_, 'arena> {
    pub(super) fn make_texts(
        &mut self,
        values: impl IntoIterator<Item = &'arena Expression<'arena>>,
    ) {
        for value in values {
            self.call_magic(value, TO_STRING);
        }
    }

    pub(super) fn interpolate(&mut self, text: &'arena CompositeString<'arena>) {
        let values = text.parts().iter().filter_map(|part| match part {
            StringPart::Expression(value) => Some(*value),
            StringPart::BracedExpression(part) => Some(part.expression),
            StringPart::Literal(_) => None,
        });
        self.make_texts(values);
    }

    pub(super) fn prefix(&mut self, unary: &'arena UnaryPrefix<'arena>) {
        if let UnaryPrefixOperator::StringCast(..) = unary.operator {
            self.make_texts([unary.operand]);
        }
        if unary.operator.is_increment_or_decrement() {
            self.uses.add(unary.operand, READ_AND_WRITE);
        }
    }

    pub(super) fn binary(&mut self, binary: &'arena Binary<'arena>) {
        match binary.operator {
            BinaryOperator::StringConcat(_) => self.make_texts([binary.lhs, binary.rhs]),
            BinaryOperator::NullCoalesce(_) => self.uses.add(binary.lhs, EXISTS_AND_READ),
            BinaryOperator::Equal(_) | BinaryOperator::NotEqual(_) => {
                self.compare(binary.lhs, binary.rhs);
                self.compare(binary.rhs, binary.lhs);
            }
            _ => {}
        }
    }

    fn compare(&mut self, value: &'arena Expression<'arena>, other: &'arena Expression<'arena>) {
        let other = self.kinds(other);
        if !other.is_empty() && other.into_iter().all(is_text) {
            self.call_magic(value, TO_STRING_TO_COMPARE);
        }
    }
}

pub fn is_text(atomic: &TAtomic) -> bool {
    matches!(
        atomic,
        TAtomic::Scalar(TScalar::String(_) | TScalar::ClassLikeString(_))
    )
}
