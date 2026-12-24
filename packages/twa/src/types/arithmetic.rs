use super::environment::Environment;
use super::kind::Kind;
use super::shape::Type;
use super::syntax::constant;
use super::{NUMBER, Types, UNTYPED};
use crate::ast::{Expr, Operator};
use crate::compiler::is_loosely_equal;
use crate::error::{Error, Result};
use serde_json::Value;
use std::rc::Rc;

const SMALL_NUMBERS: f64 = 1_000_000_000.0;

impl<'a> Types<'a> {
    pub(super) fn arithmetic(&self, operator: Operator, left: &Expr, right: &Expr, environment: &Rc<Environment>) -> Result<Type> {
        let kind = self.operation(Kind::Int, &[left, right], environment)?;
        if !self.knows(operator, left, right, environment)? {
            let is_union = self.of(left, environment)?.kind == Kind::Array;
            return Ok(Type::opaque(if is_union { "array" } else { UNTYPED }));
        }
        let can_fail = matches!(operator, Operator::Modulo | Operator::ShiftLeft | Operator::ShiftRight);
        if self.in_condition.get() && environment.parent.is_some() && can_fail && self.project.evaluate(right, environment.constant_scope(right)).is_err() {
            return Ok(Type::opaque("int"));
        }
        let is_float = |operand: &Type| operand.kind == Kind::Opaque && operand.class.as_deref() == Some("float");
        let gives_float = matches!(operator, Operator::Add | Operator::Subtract | Operator::Multiply | Operator::Divide | Operator::Power);
        if gives_float && (is_float(&self.of(left, environment)?) || is_float(&self.of(right, environment)?)) {
            return Ok(Type::opaque("float"));
        }

        let is_number = self.of(left, environment)?.is_number() || self.of(right, environment)?.is_number();
        let can_be_array = operator == Operator::Add && kind.is_opaque() && !is_number;

        Ok(match operator {
            Operator::Divide => Type::opaque(NUMBER),
            _ if can_be_array => Type::opaque(UNTYPED),
            _ => kind,
        })
    }

    pub fn knows(&self, operator: Operator, left: &Expr, right: &Expr, environment: &Rc<Environment>) -> Result<bool> {
        let kinds = [self.of(left, environment)?, self.of(right, environment)?];
        if kinds.iter().any(Type::is_opaque) {
            return Ok(true);
        }
        let are_numbers = kinds.iter().all(|kind| kind.is(&[Kind::Int, Kind::Mixed]));
        let is_known = match operator {
            Operator::Equal | Operator::NotEqual => is_loosely_equal(left, &kinds[0], right, &kinds[1]),
            Operator::Less | Operator::LessOrEqual | Operator::Greater | Operator::GreaterOrEqual | Operator::Spaceship => are_numbers,
            Operator::Add if kinds.iter().all(|kind| kind.kind == Kind::Array && !kind.nullable) => return Ok(false),
            Operator::Add
            | Operator::Subtract
            | Operator::Multiply
            | Operator::Divide
            | Operator::Modulo
            | Operator::Power
            | Operator::BitAnd
            | Operator::BitOr
            | Operator::BitXor
            | Operator::ShiftLeft
            | Operator::ShiftRight => {
                return Ok(are_numbers || !kinds.iter().all(|kind| kind.is(&[Kind::Int, Kind::Mixed, Kind::String, Kind::Bool, Kind::Null])));
            }
            _ => return Ok(true),
        };
        for (value, kind) in [left, right].into_iter().zip(&kinds).filter(|_| !is_known) {
            if let Some(class) = kind.class.as_ref().filter(|_| kind.kind == Kind::Object)
                && self.project.method(class, "__toString")?.is_some()
                && !self.has_unknown_text(kind)?
            {
                return Err(Error::at(&value.at, format!("Unsupported comparison of an object with the method {class}::__toString()")));
            }
        }

        Ok(is_known)
    }

    pub fn converts_to_integer(&self, text: &Expr, environment: &Rc<Environment>) -> bool {
        match self.project.text(constant(text, &environment.function), environment.constant_scope(text)) {
            Ok(text) => is_small_number(&text),
            Err(_) => self.options.values().all(has_small_numbers),
        }
    }
}

pub fn sums_integers(array: &Type) -> bool {
    let is_integer = |element: &Type| match element.kind {
        Kind::Opaque => element.class.as_deref() == Some("int"),
        kind => kind == Kind::Int || kind == Kind::Never,
    };

    array.kind == Kind::Array && array.element.as_ref().is_none_or(|element| !element.nullable && is_integer(element))
}

fn is_small_number(text: &str) -> bool {
    let number = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0c']);
    let end = |from: usize| number[from..].find(|symbol: char| !symbol.is_ascii_digit()).map_or(number.len(), |count| from + count);
    let sign = usize::from(number.starts_with(['-', '+']));
    let whole = end(sign);
    let fraction = if number[whole..].starts_with('.') { end(whole + 1) } else { whole };
    let marked = usize::from(number[fraction..].starts_with(['e', 'E']));
    let signed = usize::from(marked == 1 && number[fraction + marked..].starts_with(['-', '+']));
    let exponent = end(fraction + marked + signed);
    let has_exponent = exponent > fraction + marked + signed;
    let digits = number[sign..fraction].trim_start_matches(['0', '.']).len();
    let value = number[..if has_exponent { exponent } else { fraction }].parse::<f64>().unwrap_or_default();

    !number.starts_with('\x0b') && digits <= 15 && value.abs() < SMALL_NUMBERS && exponent - fraction <= 6
}

fn has_small_numbers(value: &Value) -> bool {
    match value {
        Value::String(text) => is_small_number(text),
        Value::Array(items) => items.iter().all(has_small_numbers),
        Value::Object(fields) => fields.iter().all(|(name, item)| is_small_number(name) && has_small_numbers(item)),
        _ => true,
    }
}
