use super::Builder;
use super::escape::unescape_single;
use mago_syntax::cst::{Literal, LiteralInteger, LiteralStringKind};
use twa_ir::graph::{Constant, Float, Operand};

impl Builder<'_, '_> {
    pub fn literal(&mut self, literal: &Literal) -> Operand {
        match literal {
            Literal::String(text) => {
                let raw = text.raw.strip_prefix(b"b").or_else(|| text.raw.strip_prefix(b"B")).unwrap_or(text.raw);
                let inner = raw.get(1..raw.len().saturating_sub(1)).unwrap_or_default();

                Operand::text(match text.kind {
                    LiteralStringKind::SingleQuoted => unescape_single(inner),
                    LiteralStringKind::DoubleQuoted => self.unit.unescape(inner, Some(b'"'), self.unit.line(text)),
                })
            }
            Literal::Integer(integer) => Operand::Constant(number(integer)),
            Literal::Float(float) if has_loose_separator(float.raw) => {
                self.unit.unknown(self.unit.line(float), "PHP does not accept a separator beside the point of a number");

                Operand::NULL
            }
            Literal::Float(float) => Operand::Constant(Constant::Float(Float(float.value.0))),
            Literal::True(_) => Operand::bool(true),
            Literal::False(_) => Operand::bool(false),
            Literal::Null(_) => Operand::NULL,
        }
    }
}

fn has_loose_separator(raw: &[u8]) -> bool {
    raw.windows(2).any(|pair| matches!(pair, b"._" | b"_."))
}

fn number(integer: &LiteralInteger) -> Constant {
    let digits: String = integer.raw.iter().filter(|byte| **byte != b'_').map(|byte| char::from(byte.to_ascii_lowercase())).collect();
    let (base, digits) = match digits.as_bytes() {
        [b'0', b'x', ..] => (16, &digits[2..]),
        [b'0', b'b', ..] => (2, &digits[2..]),
        [b'0', b'o', ..] => (8, &digits[2..]),
        [b'0', _, ..] => (8, &digits[1..]),
        _ => (10, digits.as_str()),
    };
    match i64::from_str_radix(digits, base) {
        Ok(value) => Constant::Int(value),
        Err(_) if base == 10 => Constant::Float(Float(digits.parse().unwrap_or(f64::INFINITY))),
        Err(_) => {
            let digits = digits.chars().filter_map(|digit| digit.to_digit(base));

            Constant::Float(Float(digits.fold(0.0, |sum, digit| sum * f64::from(base) + f64::from(digit))))
        }
    }
}
