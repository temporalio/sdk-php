use super::source::utf8_text;
use super::{Lowering, NOT_UTF8};
use crate::ast::{Node, Part};
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn interpolated<'b>(&self, parts: impl Iterator<Item = &'b cst::StringPart<'b>>) -> Node {
        parts
            .map(|part| match part {
                cst::StringPart::Literal(literal) => utf8_text(literal.value.unwrap_or(literal.raw)).map(Part::Text),
                cst::StringPart::Expression(expression) => Some(Part::Value(self.expression(expression))),
                cst::StringPart::BracedExpression(part) => Some(Part::Value(self.expression(part.expression))),
            })
            .collect::<Option<_>>()
            .map_or(Node::Unsupported(NOT_UTF8), Node::Interpolated)
    }
}

pub(super) fn nowdoc(document: &cst::DocumentString) -> Option<String> {
    document
        .parts
        .iter()
        .map(|part| match part {
            cst::StringPart::Literal(literal) => utf8_text(literal.raw),
            _ => Some(String::new()),
        })
        .collect()
}

pub(super) fn has_escaped_quote(document: &cst::DocumentString) -> bool {
    document.parts.iter().any(|part| matches!(part, cst::StringPart::Literal(literal) if literal.raw.windows(2).any(|pair| pair == b"\\\"")))
}
