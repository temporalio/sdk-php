use super::form::{Form, form};
use super::{Builder, Unit};
use crate::language::{Mode, Operator};
use crate::late::{Base, Callee, LatePlace, Place};
use mago_span::HasSpan;
use mago_syntax::cst::{CompositeString, DocumentKind, Expression, Identifier, IndirectVariable, StringPart, Variable};
use twa_ir::graph::{Link, Operand};

impl Builder<'_, '_> {
    pub fn composite(&mut self, text: &CompositeString) -> Operand {
        let line = self.unit.line(text);
        match text {
            CompositeString::Interpolated(text) => {
                let parts = self.unit.literals(text.parts.as_slice(), Some(b'"'));

                self.join(text.parts.as_slice(), parts)
            }
            CompositeString::Document(text) => {
                let parts = match text.kind {
                    DocumentKind::Heredoc => self.unit.literals(text.parts.as_slice(), None),
                    DocumentKind::Nowdoc => verbatim(text.parts.as_slice()),
                };

                self.join(text.parts.as_slice(), parts)
            }
            CompositeString::ShellExecute(text) => {
                let parts = self.unit.literals(text.parts.as_slice(), Some(b'`'));
                let command = self.join(text.parts.as_slice(), parts);

                self.call_one(Callee::Function(vec!["shell_exec".into()]), command, line)
            }
        }
    }

    fn join(&mut self, parts: &[StringPart], literals: Vec<Option<Vec<u8>>>) -> Operand {
        let mut result: Option<Operand> = None;
        for (part, literal) in parts.iter().zip(literals) {
            let line = self.unit.line(part);
            let value = match (part, literal) {
                (StringPart::Literal(_), Some(literal)) if literal.is_empty() => continue,
                (StringPart::Literal(_), literal) => Operand::text(literal.unwrap_or_default()),
                (StringPart::Expression(expression), _) => self.embedded(expression),
                (StringPart::BracedExpression(part), _) => self.expression(part.expression),
            };
            result = Some(match (result, value) {
                (None, value @ Operand::Constant(_)) => value,
                (None, value) => self.compute(Operator::ToText, vec![value], line),
                (Some(before), value) => self.compute(Operator::Concat, vec![before, value], line),
            });
        }

        result.unwrap_or_else(|| Operand::text(""))
    }

    fn embedded(&mut self, expression: &Expression) -> Operand {
        let Form::Variable(Variable::Indirect(indirect)) = form(expression) else {
            return self.expression(expression);
        };
        let line = self.unit.line(expression);
        let place = match form(indirect.expression) {
            Form::Name(identifier) if self.unit.is_joined(indirect, identifier) => Some(self.direct(identifier.value())),
            Form::Element(access) => match form(access.array) {
                Form::Name(identifier) if self.unit.is_joined(indirect, identifier) => {
                    let base = self.direct(identifier.value());
                    let index = self.expression(access.index);

                    Some(base.with(Link::Index(index)))
                }
                _ => None,
            },
            _ => None,
        };
        let message = match place {
            Some(_) => "Using ${var} in strings is deprecated, use {$var} instead",
            None => "Using ${expr} (variable variables) in strings is deprecated, use {${expr}} instead",
        };
        self.unit.notice(line, "Deprecated", message.into());
        let place = match place {
            Some(place) => place,
            None => Place::from(Base::Late(LatePlace::NamedSlot(self.expression(indirect.expression)))),
        };

        self.load(place, Mode::Value, line)
    }
}

impl Unit<'_> {
    fn is_joined(&self, whole: &IndirectVariable, name: &Identifier) -> bool {
        let (whole, name) = (whole.span(), name.span());
        let next = self.file.contents.get(name.end.offset as usize);

        name.start.offset == whole.start.offset + 2 && matches!(next, Some(b'[' | b'}'))
    }

    fn literals(&self, parts: &[StringPart], quote: Option<u8>) -> Vec<Option<Vec<u8>>> {
        let literal = |part: &StringPart| match part {
            StringPart::Literal(literal) => Some(self.unescape(literal.raw, quote, self.line(literal))),
            StringPart::Expression(_) | StringPart::BracedExpression(_) => None,
        };

        parts.iter().map(literal).collect()
    }
}

fn verbatim(parts: &[StringPart]) -> Vec<Option<Vec<u8>>> {
    let literal = |part: &StringPart| match part {
        StringPart::Literal(literal) => Some(literal.raw.to_vec()),
        StringPart::Expression(_) | StringPart::BracedExpression(_) => None,
    };

    parts.iter().map(literal).collect()
}
