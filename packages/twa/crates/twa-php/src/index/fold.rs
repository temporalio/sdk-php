use super::value::Value;
use crate::language::{self, Operator};
use twa_ir::graph::{Constant, Float, Key};

pub fn fold(operator: Operator, operands: &[Value]) -> Option<Value> {
    match (operator, operands) {
        (Operator::Copy, [value]) => return Some(value.clone()),
        (Operator::IsNull, [value]) => return value.truth().map(|_| boolean(*value == Value::Constant(Constant::Null))),
        (Operator::ToBool, [value]) => return value.truth().map(boolean),
        (Operator::Not, [value]) => return value.truth().map(|truth| boolean(!truth)),
        _ => {}
    }
    let constants: Option<Vec<_>> = operands.iter().map(|value| if let Value::Constant(constant) = value { Some(constant) } else { None }).collect();
    let result = match &constants?[..] {
        [value] => unary(operator, value),
        [Constant::Int(left), Constant::Int(right)] => integers(operator, *left, *right),
        [left, right] => mixed(operator, left, right),
        _ => None,
    };

    result.map(Value::Constant)
}

fn boolean(value: bool) -> Value {
    Value::Constant(Constant::Bool(value))
}

fn unary(operator: Operator, value: &Constant) -> Option<Constant> {
    match (operator, value) {
        (Operator::Negate, Constant::Int(i64::MIN)) => Some(Constant::Float(Float(-(i64::MIN as f64)))),
        (Operator::Negate, Constant::Int(value)) => Some(Constant::Int(-value)),
        (Operator::Negate, Constant::Float(value)) => Some(Constant::Float(Float(-value.0))),
        (Operator::Plus, Constant::Int(_) | Constant::Float(_)) => Some(value.clone()),
        (Operator::Complement, Constant::Int(value)) => Some(Constant::Int(!value)),
        _ => None,
    }
}

fn integers(operator: Operator, left: i64, right: i64) -> Option<Constant> {
    let float = |value: f64| Constant::Float(Float(value));
    let or_float = |value: Option<i64>, other: f64| value.map_or(float(other), Constant::Int);
    let (real, second) = (left as f64, right as f64);
    let shift = u32::try_from(right).ok();

    Some(match operator {
        Operator::Add => or_float(left.checked_add(right), real + second),
        Operator::Subtract => or_float(left.checked_sub(right), real - second),
        Operator::Multiply => or_float(left.checked_mul(right), real * second),
        Operator::Divide if right != 0 => match left.checked_rem(right) {
            Some(0) => Constant::Int(left / right),
            _ => float(real / second),
        },
        Operator::Modulo if right != 0 => Constant::Int(left.wrapping_rem(right)),
        Operator::Power if right >= 0 => or_float(shift.and_then(|power| left.checked_pow(power)), real.powf(second)),
        Operator::And => Constant::Int(left & right),
        Operator::Or => Constant::Int(left | right),
        Operator::Xor => Constant::Int(left ^ right),
        Operator::ShiftLeft => Constant::Int(left.checked_shl(shift?).unwrap_or(0)),
        Operator::ShiftRight => Constant::Int(left >> shift?.min(63)),
        Operator::Concat => Constant::text(&format!("{left}{right}")),
        Operator::Equal | Operator::Identical => Constant::Bool(left == right),
        Operator::NotEqual | Operator::NotIdentical => Constant::Bool(left != right),
        Operator::Less => Constant::Bool(left < right),
        Operator::LessOrEqual => Constant::Bool(left <= right),
        _ => return None,
    })
}

fn mixed(operator: Operator, left: &Constant, right: &Constant) -> Option<Constant> {
    match operator {
        Operator::Identical => return Some(Constant::Bool(is_identical(left, right))),
        Operator::NotIdentical => return Some(Constant::Bool(!is_identical(left, right))),
        Operator::Concat => return Some(Constant::Text([text(left)?, text(right)?].concat().into())),
        _ => {}
    }
    let (left, right) = (real(left)?, real(right)?);

    Some(match operator {
        Operator::Add => Constant::Float(Float(left + right)),
        Operator::Subtract => Constant::Float(Float(left - right)),
        Operator::Multiply => Constant::Float(Float(left * right)),
        Operator::Divide if right != 0.0 => Constant::Float(Float(left / right)),
        Operator::Power => Constant::Float(Float(left.powf(right))),
        Operator::Equal => Constant::Bool(left == right),
        Operator::NotEqual => Constant::Bool(left != right),
        Operator::Less => Constant::Bool(left < right),
        Operator::LessOrEqual => Constant::Bool(left <= right),
        _ => return None,
    })
}

fn is_identical(left: &Constant, right: &Constant) -> bool {
    match (left, right) {
        (Constant::Float(left), Constant::Float(right)) => left.0 == right.0,
        (left, right) => left == right,
    }
}

fn real(value: &Constant) -> Option<f64> {
    match value {
        Constant::Int(value) => Some(*value as f64),
        Constant::Float(value) => Some(value.0),
        _ => None,
    }
}

fn text(value: &Constant) -> Option<Vec<u8>> {
    match value {
        Constant::Absent | Constant::Float(_) => None,
        Constant::Null | Constant::Bool(false) => Some(vec![]),
        Constant::Bool(true) => Some(b"1".to_vec()),
        Constant::Int(value) => Some(value.to_string().into_bytes()),
        Constant::Text(text) => Some(text.to_vec()),
    }
}

pub fn key(value: &Value) -> Option<Key> {
    if let Value::Constant(constant) = value { language::key(constant) } else { None }
}
