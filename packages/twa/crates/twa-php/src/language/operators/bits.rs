use super::super::number::{integer, number};
use super::super::outcome::{Outcome, Raises};
use super::super::types::Types;
use super::{Operator, each_pair, each_type, operand};
use twa_ir::effect::Effect;
use twa_ir::graph::Constant;
use twa_ir::value::Content;

pub fn effect(operator: Operator, operands: &[Content]) -> Effect {
    if operator == Operator::Complement {
        return each_type(operands, complemented).effect();
    }
    let is_shift = matches!(operator, Operator::ShiftLeft | Operator::ShiftRight);
    let is_negative = is_shift && can_be_negative(&operand(operands, 1));

    each_pair(operands, |left, right| pair(left, right, is_shift, is_negative)).effect()
}

fn pair(left: Types, right: Types, is_shift: bool, is_negative: bool) -> Outcome {
    let both = left | right;
    if both.has(Types::OBJECT) {
        return Outcome { types: Types::OBJECT, raises: Raises::EACH };
    }
    if both.has(Types::ARRAY | Types::CLOSURE) {
        return Outcome::raises(Raises::TYPE_ERROR);
    }
    if both == Types::TEXT && !is_shift {
        return Outcome::gives(Types::TEXT);
    }
    let raised = if both.has(Types::TEXT) { Raises::TYPE_ERROR } else { Raises::NOTHING };

    Outcome::gives(Types::INT).or(raised | if is_negative { Raises::ARITHMETIC_ERROR } else { Raises::NOTHING })
}

fn complemented(own: Types) -> Outcome {
    if own.has(Types::NUMBER) {
        return Outcome::gives(Types::INT);
    }
    if own.has(Types::TEXT) {
        return Outcome::gives(Types::TEXT);
    }

    if own.has(Types::OBJECT) { Outcome { types: Types::OBJECT, raises: Raises::EACH } } else { Outcome::raises(Raises::TYPE_ERROR) }
}

fn can_be_negative(content: &Content) -> bool {
    let is_negative = |constant: &Constant| integer(constant).is_none_or(|number| number < 0);

    Types::of(content).has(Types::ARRAY | Types::ANY_OBJECT) || content.is_open() || content.constants().any(is_negative)
}

fn integers(constants: &[Constant]) -> Option<(i64, i64)> {
    let [left, right] = constants else { return None };

    Some((integer(&number(left)?)?, integer(&number(right)?)?))
}

fn calculated(constants: &[Constant], calculate: fn(i64, i64) -> i64) -> Option<Constant> {
    if constants.iter().all(|constant| matches!(constant, Constant::Text(_))) {
        return None;
    }
    let (left, right) = integers(constants)?;

    Some(Constant::Int(calculate(left, right)))
}

fn shifted(constants: &[Constant], shift: fn(i64, u32) -> i64) -> Option<Constant> {
    let (value, count) = integers(constants)?;
    let count = u32::try_from(count.min(64)).ok()?;

    Some(Constant::Int(shift(value, count)))
}

pub fn and(constants: &[Constant]) -> Option<Constant> {
    calculated(constants, |left, right| left & right)
}

pub fn or(constants: &[Constant]) -> Option<Constant> {
    calculated(constants, |left, right| left | right)
}

pub fn xor(constants: &[Constant]) -> Option<Constant> {
    calculated(constants, |left, right| left ^ right)
}

pub fn shift_left(constants: &[Constant]) -> Option<Constant> {
    shifted(constants, |value, count| value.checked_shl(count).unwrap_or(0))
}

pub fn shift_right(constants: &[Constant]) -> Option<Constant> {
    shifted(constants, |value, count| value >> count.min(63))
}

pub fn complement(constants: &[Constant]) -> Option<Constant> {
    match constants.first()? {
        value @ (Constant::Int(_) | Constant::Float(_)) => integer(value).map(|number| Constant::Int(!number)),
        _ => None,
    }
}
