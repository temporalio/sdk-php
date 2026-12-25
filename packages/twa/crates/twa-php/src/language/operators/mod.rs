mod arithmetic;
mod bits;
mod compare;
mod convert;
mod copy;
mod declared;
mod elements;
mod other;

pub use declared::{Mode, Operator};

use super::outcome::Outcome;
use super::types::Types;
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Fold};
use twa_ir::value::Content;

fn operand(operands: &[Content], position: usize) -> Content {
    operands.get(position).cloned().unwrap_or_else(|| Content::constant(Constant::Absent))
}

fn can_be(operands: &[Content], types: Types) -> bool {
    let value = operand(operands, 0);

    value.has_cells() || Types::of(&value).has(types)
}

fn each_pair(operands: &[Content], case: impl Fn(Types, Types) -> Outcome) -> Outcome {
    let (left, right) = (Types::of(&operand(operands, 0)), Types::of(&operand(operands, 1)));
    let pairs = left.each().flat_map(|left| right.each().map(move |right| (left, right)));

    pairs.fold(Outcome::default(), |outcome, (left, right)| outcome.join(case(left, right)))
}

fn each_type(operands: &[Content], case: impl Fn(Types) -> Outcome) -> Outcome {
    Types::of(&operand(operands, 0)).each().fold(Outcome::default(), |outcome, own| outcome.join(case(own)))
}

impl Operator {
    pub fn effect(self, operands: &[Content]) -> Effect {
        match self {
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide | Self::Power | Self::Modulo => arithmetic::binary(self, operands),
            Self::Plus | Self::Negate | Self::Increment | Self::Decrement => arithmetic::unary(self, operands),
            Self::And | Self::Or | Self::Xor | Self::ShiftLeft | Self::ShiftRight | Self::Complement => bits::effect(self, operands),
            Self::Equal | Self::NotEqual | Self::Less | Self::LessOrEqual | Self::Compare => compare::effect(self, operands),
            Self::Concat | Self::Echo | Self::ToBool | Self::ToInt | Self::ToFloat | Self::ToText | Self::ToArray | Self::ToObject | Self::ToNull => {
                convert::effect(self, operands)
            }
            Self::Array | Self::Items | Self::Map | Self::WithElement | Self::WithLast | Self::Spread | Self::Count | Self::ItemAt | Self::KeyAt => {
                elements::effect(self, operands)
            }
            Self::IsNull if !can_be(operands, Types::NOTHING) => Outcome::gives(Types::FALSE).effect(),
            Self::Not | Self::LogicalXor | Self::Identical | Self::NotIdentical | Self::IsNull | Self::InstanceOf => Outcome::gives(Types::BOOL).effect(),
            Self::Copy
            | Self::Unmatched
            | Self::NoObject
            | Self::Chain
            | Self::Clone
            | Self::Silence
            | Self::Restore
            | Self::Throwable
            | Self::Typed
            | Self::Converted
            | Self::Claimed
            | Self::Offset
            | Self::Destroy => other::effect(self, operands),
        }
    }

    fn fold(self) -> Option<Fold> {
        Some(match self {
            Self::Add => arithmetic::add,
            Self::Subtract => arithmetic::subtract,
            Self::Multiply => arithmetic::multiply,
            Self::Divide => arithmetic::divide,
            Self::Modulo => arithmetic::modulo,
            Self::Power => arithmetic::power,
            Self::Plus => arithmetic::plus,
            Self::Negate => arithmetic::negate,
            Self::Increment => arithmetic::increment,
            Self::Decrement => arithmetic::decrement,
            Self::And => bits::and,
            Self::Or => bits::or,
            Self::Xor => bits::xor,
            Self::ShiftLeft => bits::shift_left,
            Self::ShiftRight => bits::shift_right,
            Self::Complement => bits::complement,
            Self::Equal => compare::equal,
            Self::NotEqual => compare::not_equal,
            Self::Less => compare::less,
            Self::LessOrEqual => compare::less_or_equal,
            Self::Compare => compare::order,
            Self::Identical => compare::identical,
            Self::NotIdentical => compare::not_identical,
            Self::IsNull => compare::is_null,
            Self::Concat => convert::concat,
            Self::ToText => convert::to_text,
            Self::ToBool => convert::to_bool,
            Self::ToInt => convert::to_int,
            Self::ToFloat => convert::to_float,
            Self::ToNull => convert::to_null,
            Self::Not => convert::not,
            Self::LogicalXor => convert::logical_xor,
            _ => return None,
        })
    }
}

impl Mode {
    pub fn effect(self, operands: &[Content]) -> Effect {
        copy::effect(self, operands)
    }

    fn fold(self) -> Option<Fold> {
        copy::fold(self)
    }
}
