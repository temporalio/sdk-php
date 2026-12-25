use super::super::number::truth;
use super::super::outcome::Outcome;
use super::super::truth::{opposite, truths};
use super::super::types::Types;
use super::{Mode, can_be, operand};
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Fold};
use twa_ir::value::Content;

pub fn effect(mode: Mode, operands: &[Content]) -> Effect {
    match mode {
        Mode::IsSet if !can_be(operands, Types::NOTHING) => Outcome::gives(Types::TRUE).effect(),
        Mode::Exists if !can_be(operands, Types::ABSENT) => Outcome::gives(Types::TRUE).effect(),
        Mode::IsEmpty => Outcome::gives(opposite(truths(&operand(operands, 0)))).effect(),
        Mode::IsSet | Mode::Exists => Outcome::gives(Types::BOOL).effect(),
        _ => Effect::pure(operand(operands, 0)),
    }
}

pub fn fold(mode: Mode) -> Option<Fold> {
    match mode {
        Mode::Value | Mode::Quiet | Mode::Update | Mode::Step | Mode::List | Mode::Property => Some(present),
        Mode::IsSet => Some(is_set),
        Mode::IsEmpty => Some(is_empty),
        Mode::Exists => Some(exists),
        Mode::Raw => None,
    }
}

fn present(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| if *constant == Constant::Absent { Constant::Null } else { constant.clone() })
}

fn is_set(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| Constant::Bool(!matches!(constant, Constant::Absent | Constant::Null)))
}

fn is_empty(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| Constant::Bool(!truth(constant)))
}

fn exists(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| Constant::Bool(*constant != Constant::Absent))
}
