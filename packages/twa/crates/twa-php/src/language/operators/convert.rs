use super::super::elements::{array_of, has_handles, some_of};
use super::super::number::{float, integer, plain_float, text, truth};
use super::super::outcome::{Outcome, Raises};
use super::super::truth::truths;
use super::super::types::Types;
use super::{Operator, each_type, operand};
use twa_ir::effect::{Effect, Read, Writes};
use twa_ir::graph::Constant;
use twa_ir::value::Content;

pub fn effect(operator: Operator, operands: &[Content]) -> Effect {
    match operator {
        Operator::Concat => written(operands).effect_with(Content::text_after(&operand(operands, 0))),
        Operator::ToText => written(&operands[..1.min(operands.len())]).effect(),
        Operator::Echo => Effect { reads: vec![Read::Output], ..Outcome { types: Types::NULL, ..written(operands) }.effect() },
        Operator::ToBool => Outcome::gives(truths(&operand(operands, 0))).effect(),
        Operator::ToInt => Outcome::gives(Types::INT).effect(),
        Operator::ToFloat => Outcome::gives(Types::FLOAT).effect(),
        Operator::ToArray => to_array(&operand(operands, 0)),
        Operator::ToObject => to_object(&operand(operands, 0)),
        Operator::ToNull => Outcome::gives(Types::NULL).effect(),
        _ => Outcome::gives(Types::BOOL).effect(),
    }
}

pub fn written(operands: &[Content]) -> Outcome {
    let each = operands.iter().map(|content| {
        each_type(std::slice::from_ref(content), |own| {
            Outcome::raises(if own.has(Types::OBJECT) {
                Raises::RUNS_OUTSIDE_CODE
            } else if own.has(Types::CLOSURE) {
                Raises::ERROR
            } else {
                Raises::NOTHING
            })
        })
    });

    each.fold(Outcome::gives(Types::TEXT), Outcome::join)
}

fn to_array(value: &Content) -> Effect {
    let types = Types::of(value);
    if types.has(Types::OBJECT) {
        return Effect { writes: Writes::Given, ..Outcome::gives(Types::ARRAY).effect() };
    }
    let simple = value.keep(|part| !Types::of(part).has(Types::ARRAY | Types::NOTHING));
    let mut result = array_of(&simple);
    result.join(&some_of(std::slice::from_ref(value)), &mut vec![]);

    Outcome::gives(Types::ARRAY).effect_with(result)
}

fn to_object(value: &Content) -> Effect {
    let mut result = value.keep(|part| Types::of(part).is_only(Types::ANY_OBJECT));
    if Types::of(value).without(Types::ANY_OBJECT) != Types::NONE {
        result.join(&Content::instance("stdClass".into()), &mut vec![]);
    }
    let is_kept = Types::of(value).has(Types::ARRAY) && has_handles(value);
    let writes = if is_kept { Writes::Given } else { Writes::Nothing };

    Effect { writes, ..Outcome::gives(Types::OBJECT).effect_with(result) }
}

pub fn concat(constants: &[Constant]) -> Option<Constant> {
    let [left, right] = constants else { return None };

    Some(Constant::Text([text(left)?, text(right)?].concat().into()))
}

pub fn to_text(constants: &[Constant]) -> Option<Constant> {
    Some(Constant::Text(text(constants.first()?)?.into()))
}

pub fn to_bool(constants: &[Constant]) -> Option<Constant> {
    Some(Constant::Bool(truth(constants.first()?)))
}

pub fn not(constants: &[Constant]) -> Option<Constant> {
    Some(Constant::Bool(!truth(constants.first()?)))
}

pub fn logical_xor(constants: &[Constant]) -> Option<Constant> {
    let [left, right] = constants else { return None };

    Some(Constant::Bool(truth(left) != truth(right)))
}

pub fn to_int(constants: &[Constant]) -> Option<Constant> {
    integer(constants.first()?).map(Constant::Int)
}

pub fn to_float(constants: &[Constant]) -> Option<Constant> {
    plain_float(constants.first()?).map(float)
}

pub fn to_null(_: &[Constant]) -> Option<Constant> {
    Some(Constant::Null)
}
