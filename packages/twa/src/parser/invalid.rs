use super::Lowering;
use crate::ast::At;
use crate::error::{Action, Error, MAX_NESTING, Result, SHORTER_NESTING};
use mago_database::file::File;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{self};
use mago_syntax::error::{ParseError, SyntaxError};

impl Lowering<'_> {
    pub(super) fn first_invalid(&self, span: &Span, bodies: &[Span]) -> Option<At> {
        let inside = self.invalid.iter().copied().find(|offset| contains(span, *offset) && !bodies.iter().any(|body| contains(body, *offset)));
        inside.or(self.outside).map(|offset| self.at_offset(offset))
    }
}

pub(crate) fn readable(program: &cst::Program, file: &File, path: &str) -> Result<()> {
    if let Some(error) = program.errors.first() {
        let at = At { file: path.into(), line: file.line_number(error.span().start.offset) + 1, span: 0..0 };
        let action = match error {
            ParseError::RecursionLimitExceeded(_) | ParseError::SyntaxError(SyntaxError::RecursionLimitExceeded(..)) => SHORTER_NESTING,
            _ => Action::Do("Correct the syntax of the file"),
        };
        return Err(Error::refused(&at, error.to_string(), &action));
    }
    let mut pending = vec![(cst::Node::Program(program), 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth > MAX_NESTING {
            let mut first = node;
            while let Some(&child) = first.children().first() {
                first = child;
            }
            return Err(Error::nested(&At { file: path.into(), line: file.line_number(first.span().start.offset) + 1, span: 0..0 }));
        }
        node.visit_children(|child| pending.push((child, depth + 1)));
    }

    Ok(())
}

pub(super) fn invalid_offsets(content: &[u8], trivia: &[cst::Trivia]) -> Vec<u32> {
    let mut offsets = vec![];
    let mut start = 0;
    while let Err(error) = std::str::from_utf8(&content[start..]) {
        let offset = start + error.valid_up_to();
        offsets.push(offset);
        start = offset + error.error_len().unwrap_or(content.len() - offset);
    }
    offsets
        .into_iter()
        .filter_map(|offset| u32::try_from(offset).ok())
        .filter(|offset| !trivia.iter().any(|item| item.kind.is_comment() && contains(&item.span, *offset)))
        .collect()
}

pub(super) fn class_spans(statements: &[cst::Statement], spans: &mut Vec<Span>) {
    for statement in statements {
        match statement {
            cst::Statement::Namespace(namespace) => class_spans(namespace.statements().as_slice(), spans),
            cst::Statement::Class(_) | cst::Statement::Interface(_) | cst::Statement::Enum(_) | cst::Statement::Trait(_) => spans.push(statement.span()),
            _ => {}
        }
    }
}

pub(super) fn contains(span: &Span, offset: u32) -> bool {
    span.start.offset <= offset && offset < span.end.offset
}
