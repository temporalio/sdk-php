use super::super::elements::some_of;
use super::super::number::{float, integer, number};
use super::super::outcome::{Outcome, Raises};
use super::super::types::Types;
use super::{Operator, each_pair, each_type, operand};
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Float};
use twa_ir::value::Content;

pub fn binary(operator: Operator, operands: &[Content]) -> Effect {
    let is_zero = can_be_zero(&operand(operands, 1), operator);
    let outcome = each_pair(operands, |left, right| pair(operator, left, right, is_zero));
    if operator == Operator::Add && outcome.types.has(Types::ARRAY) {
        let joined = some_of(operands);
        let mut result = outcome.types.without(Types::ARRAY).content();
        result.join(&joined, &mut vec![]);

        return outcome.effect_with(result);
    }

    outcome.effect()
}

pub fn unary(operator: Operator, operands: &[Content]) -> Effect {
    each_type(operands, |own| match operator {
        Operator::Plus | Operator::Negate => pair(Operator::Multiply, own, Types::INT, false),
        _ => step(operator, own),
    })
    .effect()
}

fn pair(operator: Operator, left: Types, right: Types, can_be_zero: bool) -> Outcome {
    let both = left | right;
    if both.has(Types::OBJECT) {
        return Outcome { types: Types::OBJECT, raises: Raises::EACH };
    }
    if both.has(Types::ARRAY | Types::CLOSURE) {
        let is_union = operator == Operator::Add && both == Types::ARRAY;

        return if is_union { Outcome::gives(Types::ARRAY) } else { Outcome::raises(Raises::TYPE_ERROR) };
    }
    let raised = if both.has(Types::TEXT) { Raises::TYPE_ERROR } else { Raises::NOTHING };
    let division = if can_be_zero { Raises::DIVISION_BY_ZERO } else { Raises::NOTHING };
    let types = if both.has(Types::FLOAT) { Types::FLOAT } else { Types::NUMBER };

    match operator {
        Operator::Modulo => Outcome::gives(Types::INT).or(raised | division),
        Operator::Divide => Outcome::gives(types).or(raised | division),
        _ => Outcome::gives(types).or(raised),
    }
}

fn step(operator: Operator, own: Types) -> Outcome {
    let is_increment = operator == Operator::Increment;
    if own.has(Types::NOTHING) {
        return Outcome::gives(if is_increment { Types::INT } else { Types::NULL });
    }
    if own.has(Types::BOOL | Types::FLOAT) {
        return Outcome::gives(own);
    }
    if own.has(Types::INT) {
        return Outcome::gives(Types::NUMBER);
    }
    if own.has(Types::TEXT) {
        return Outcome::gives(Types::NUMBER | Types::TEXT);
    }

    if own.has(Types::OBJECT) { Outcome { types: Types::OBJECT, raises: Raises::EACH } } else { Outcome::raises(Raises::TYPE_ERROR) }
}

fn can_be_zero(content: &Content, operator: Operator) -> bool {
    let is_zero = |constant: &Constant| match operator {
        Operator::Modulo => integer(constant).is_none_or(|number| number == 0),
        _ => matches!(number(constant), None | Some(Constant::Int(0) | Constant::Float(Float(0.0)))),
    };

    Types::of(content).has(Types::ARRAY | Types::ANY_OBJECT) || content.is_open() || content.constants().any(is_zero)
}

fn numbers(constants: &[Constant]) -> Option<(Constant, Constant)> {
    let [left, right] = constants else { return None };

    Some((number(left)?, number(right)?))
}

fn calculated(constants: &[Constant], whole: fn(i64, i64) -> Option<i64>, broken: fn(f64, f64) -> f64) -> Option<Constant> {
    match numbers(constants)? {
        (Constant::Int(left), Constant::Int(right)) => Some(whole(left, right).map_or_else(|| float(broken(left as f64, right as f64)), Constant::Int)),
        (left, right) => Some(float(broken(as_float(&left)?, as_float(&right)?))),
    }
}

fn as_float(constant: &Constant) -> Option<f64> {
    match constant {
        Constant::Int(number) => Some(*number as f64),
        Constant::Float(Float(number)) => Some(*number),
        _ => None,
    }
}

pub fn add(constants: &[Constant]) -> Option<Constant> {
    calculated(constants, i64::checked_add, |left, right| left + right)
}

pub fn subtract(constants: &[Constant]) -> Option<Constant> {
    calculated(constants, i64::checked_sub, |left, right| left - right)
}

pub fn multiply(constants: &[Constant]) -> Option<Constant> {
    calculated(constants, i64::checked_mul, |left, right| left * right)
}

pub fn divide(constants: &[Constant]) -> Option<Constant> {
    let (_, right) = numbers(constants)?;
    if as_float(&right)? == 0.0 {
        return None;
    }

    calculated(constants, |left, right| (left.checked_rem(right) == Some(0)).then(|| left / right), |left, right| left / right)
}

pub fn modulo(constants: &[Constant]) -> Option<Constant> {
    let (left, right) = numbers(constants)?;
    let (left, right) = (integer(&left)?, integer(&right)?);

    (right != 0).then(|| Constant::Int(left.wrapping_rem(right)))
}

pub fn power(constants: &[Constant]) -> Option<Constant> {
    match numbers(constants)? {
        (Constant::Int(base), Constant::Int(exponent)) => base.checked_pow(u32::try_from(exponent).ok()?).map(Constant::Int),
        _ => None,
    }
}

pub fn plus(constants: &[Constant]) -> Option<Constant> {
    multiply(&[constants.first()?.clone(), Constant::Int(1)])
}

pub fn negate(constants: &[Constant]) -> Option<Constant> {
    multiply(&[constants.first()?.clone(), Constant::Int(-1)])
}

pub fn increment(constants: &[Constant]) -> Option<Constant> {
    match constants.first()? {
        Constant::Absent | Constant::Null => Some(Constant::Int(1)),
        value @ Constant::Bool(_) => Some(value.clone()),
        value @ (Constant::Int(_) | Constant::Float(_)) => add(&[value.clone(), Constant::Int(1)]),
        Constant::Text(_) => None,
    }
}

pub fn decrement(constants: &[Constant]) -> Option<Constant> {
    match constants.first()? {
        Constant::Absent | Constant::Null => Some(Constant::Null),
        value @ Constant::Bool(_) => Some(value.clone()),
        value @ (Constant::Int(_) | Constant::Float(_)) => subtract(&[value.clone(), Constant::Int(1)]),
        Constant::Text(_) => None,
    }
}
