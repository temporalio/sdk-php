use super::super::classes;
use super::super::elements::holds_objects;
use super::super::number::{numeric, plain_float, text, truth};
use super::super::outcome::{Outcome, Raises};
use super::super::types::Types;
use super::{Operator, each_pair};
use std::cmp::Ordering;
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Float};
use twa_ir::value::{Atom, Content};

const DATE: &str = "DateTimeInterface";

pub fn effect(operator: Operator, operands: &[Content]) -> Effect {
    let result = if operator == Operator::Compare { Types::INT } else { Types::BOOL };

    Outcome { types: result, raises: each_pair(operands, |left, right| Outcome::raises(raised(left, right, operands))).raises }.effect()
}

pub fn raised(left: Types, right: Types, operands: &[Content]) -> Raises {
    let both = left | right;
    if both == Types::ARRAY {
        return if operands.iter().any(holds_objects) { Raises::RUNS_OUTSIDE_CODE } else { Raises::NOTHING };
    }

    if both.has(Types::OBJECT) && !operands.iter().all(is_date) { Raises::RUNS_OUTSIDE_CODE } else { Raises::NOTHING }
}

fn is_date(content: &Content) -> bool {
    let atom = |atom: &Atom| if let Atom::Object(_, class) = atom { classes::is_a(class, DATE) } else { false };
    let is_open = !content.kinds().is_empty() || content.array().is_some();

    !is_open && content.atoms().iter().all(atom) && content.classes().iter().all(|class| classes::is_a(class, DATE))
}

fn compared(constants: &[Constant]) -> Option<Option<Ordering>> {
    let [left, right] = constants else { return None };
    let is_nothing = |constant: &Constant| matches!(constant, Constant::Absent | Constant::Null);

    Some(match (left, right) {
        (Constant::Text(left), Constant::Text(right)) => texts(left, right)?,
        (value, Constant::Text(text)) if is_nothing(value) => Some(if text.is_empty() { Ordering::Equal } else { Ordering::Less }),
        (Constant::Text(text), value) if is_nothing(value) => Some(if text.is_empty() { Ordering::Equal } else { Ordering::Greater }),
        (left, right) if [left, right].iter().any(|value| is_nothing(value) || matches!(value, Constant::Bool(_))) => Some(truth(left).cmp(&truth(right))),
        (Constant::Int(left), Constant::Int(right)) => Some(left.cmp(right)),
        (left, Constant::Text(text)) => with_text(left, text)?,
        (Constant::Text(text), right) => with_text(right, text)?.map(Ordering::reverse),
        (left, right) => plain_float(left)?.partial_cmp(&plain_float(right)?),
    })
}

fn texts(left: &[u8], right: &[u8]) -> Option<Option<Ordering>> {
    if left == right {
        return Some(Some(Ordering::Equal));
    }
    match (numeric(left).filter(|own| own.is_whole), numeric(right).filter(|own| own.is_whole)) {
        (Some(left), Some(right)) => match (left.number, right.number) {
            (Constant::Int(left), Constant::Int(right)) => Some(Some(left.cmp(&right))),
            _ => None,
        },
        _ => Some(Some(left.cmp(right))),
    }
}

fn with_text(value: &Constant, other: &[u8]) -> Option<Option<Ordering>> {
    match (value, numeric(other).filter(|own| own.is_whole)) {
        (Constant::Int(left), Some(numeric)) => match numeric.number {
            Constant::Int(right) => Some(Some(left.cmp(&right))),
            right => Some((*left as f64).partial_cmp(&plain_float(&right)?)),
        },
        (Constant::Float(Float(left)), Some(numeric)) => Some(left.partial_cmp(&plain_float(&numeric.number)?)),
        (value, None) => Some(Some(text(value)?.as_slice().cmp(other))),
        _ => None,
    }
}

fn same(constants: &[Constant]) -> Option<bool> {
    let [left, right] = constants else { return None };

    Some(match (left, right) {
        (Constant::Absent | Constant::Null, Constant::Absent | Constant::Null) => true,
        (Constant::Float(Float(left)), Constant::Float(Float(right))) => left == right,
        (left, right) => left == right,
    })
}

fn tested(constants: &[Constant], test: fn(Option<Ordering>) -> bool) -> Option<Constant> {
    compared(constants).map(|order| Constant::Bool(test(order)))
}

pub fn equal(constants: &[Constant]) -> Option<Constant> {
    tested(constants, |order| order == Some(Ordering::Equal))
}

pub fn not_equal(constants: &[Constant]) -> Option<Constant> {
    tested(constants, |order| order != Some(Ordering::Equal))
}

pub fn less(constants: &[Constant]) -> Option<Constant> {
    tested(constants, |order| order == Some(Ordering::Less))
}

pub fn less_or_equal(constants: &[Constant]) -> Option<Constant> {
    tested(constants, |order| matches!(order, Some(Ordering::Less | Ordering::Equal)))
}

pub fn order(constants: &[Constant]) -> Option<Constant> {
    compared(constants).map(|order| Constant::Int(order.map_or(1, |order| order as i64)))
}

pub fn identical(constants: &[Constant]) -> Option<Constant> {
    same(constants).map(Constant::Bool)
}

pub fn not_identical(constants: &[Constant]) -> Option<Constant> {
    same(constants).map(|is_same| Constant::Bool(!is_same))
}

pub fn is_null(constants: &[Constant]) -> Option<Constant> {
    Some(Constant::Bool(matches!(constants.first()?, Constant::Absent | Constant::Null)))
}
