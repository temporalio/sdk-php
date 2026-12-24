use super::Lowering;
use crate::ast::At;
use mago_span::HasSpan;

impl Lowering<'_> {
    pub(super) fn at(&self, node: &impl HasSpan) -> At {
        let span = node.span();
        At { span: span.start.offset..span.end.offset, ..self.at_offset(span.start.offset) }
    }

    pub(super) fn at_offset(&self, offset: u32) -> At {
        At { file: self.path.clone(), line: self.file.line_number(offset) + 1, span: offset..offset }
    }
}

pub(super) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub(super) fn utf8_text(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes).ok().map(String::from)
}

pub(super) fn variable(name: &[u8]) -> String {
    text(name).trim_start_matches('$').to_string()
}
