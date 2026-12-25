use super::types::Types;
use std::ops::{BitOr, BitOrAssign};
use twa_ir::effect::{Effect, Throws, Writes};
use twa_ir::graph::Name;
use twa_ir::value::Content;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Raises(u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub types: Types,
    pub raises: Raises,
}

impl Raises {
    pub const NOTHING: Self = Self(0);
    pub const TYPE_ERROR: Self = Self(1);
    pub const DIVISION_BY_ZERO: Self = Self(1 << 1);
    pub const ARITHMETIC_ERROR: Self = Self(1 << 2);
    pub const ERROR: Self = Self(1 << 3);
    pub const VALUE_ERROR: Self = Self(1 << 4);
    pub const ARGUMENT_COUNT: Self = Self(1 << 5);
    pub const EACH: Self = Self(1 << 6);
    pub const RUNS_OUTSIDE_CODE: Self = Self(1 << 7);

    const CLASSES: [(Self, &'static str); 6] = [
        (Self::TYPE_ERROR, "TypeError"),
        (Self::DIVISION_BY_ZERO, "DivisionByZeroError"),
        (Self::ARITHMETIC_ERROR, "ArithmeticError"),
        (Self::ERROR, "Error"),
        (Self::VALUE_ERROR, "ValueError"),
        (Self::ARGUMENT_COUNT, "ArgumentCountError"),
    ];

    pub fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn classes(self) -> impl Iterator<Item = Name> {
        Self::CLASSES.into_iter().filter(move |(own, _)| self.has(*own)).map(|(_, class)| class.into())
    }

    pub fn throws(self) -> Throws {
        if self == Self::NOTHING {
            return Throws::Nothing;
        }

        if self.has(Self::EACH) { Throws::Any } else { Throws::Classes(self.classes().collect()) }
    }

    pub fn with(self, result: Content) -> Effect {
        let returns = !result.is_nothing();
        if self.has(Self::RUNS_OUTSIDE_CODE) {
            return Effect { is_assumed: false, returns, ..Effect::unknown(result) };
        }

        Effect { throws: self.throws(), writes: Writes::Nothing, returns, ..Effect::pure(result) }
    }
}

impl BitOr for Raises {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Raises {
    fn bitor_assign(&mut self, other: Self) {
        *self = *self | other;
    }
}

impl Outcome {
    pub fn gives(types: Types) -> Self {
        Self { types, raises: Raises::NOTHING }
    }

    pub fn raises(raises: Raises) -> Self {
        Self { types: Types::NONE, raises }
    }

    pub fn or(self, raises: Raises) -> Self {
        Self { raises: self.raises | raises, ..self }
    }

    pub fn join(self, other: Self) -> Self {
        Self { types: self.types | other.types, raises: self.raises | other.raises }
    }

    pub fn effect(self) -> Effect {
        self.effect_with(self.types.content())
    }

    pub fn effect_with(self, result: Content) -> Effect {
        self.raises.with(result)
    }
}
