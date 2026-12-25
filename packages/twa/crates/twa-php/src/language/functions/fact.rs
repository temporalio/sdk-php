use super::super::types::Types;
use super::when::When;
use crate::versions::Versions;
use twa_ir::effect::Read;

#[derive(Clone, Copy, Debug)]
pub enum Gives {
    Declared,
    Types(Types),
    ArrayOf(Types),
    ArrayOrOld(Types, usize),
    ItemsOf(&'static [usize]),
    ItemsOfAll,
    ItemOf(usize, Types),
    ItemsAnd(usize, usize),
    CurrentOf(usize),
    CountOf(usize),
    IsOf(Types),
    ArgumentOr(usize, Types),
    Receiver,
    ReceiverOrDeclared,
    GroupsOf(usize),
    ArrayOfOperand(usize),
    ItemOfAll,
    Formatted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Objects {
    Used,
    Held,
    Kept,
}

#[derive(Clone, Copy, Debug)]
pub struct Fact {
    pub name: &'static str,
    pub versions: Versions,
    pub most_arguments: usize,
    pub raises: Option<&'static [(When, &'static str)]>,
    pub reads: &'static [(When, Read)],
    pub objects: Objects,
    pub gives: Gives,
    pub more: Types,
    pub writes: Gives,
    pub last_callbacks: usize,
}

pub const fn row(name: &'static str) -> Fact {
    Fact {
        name,
        versions: Versions::ALL,
        most_arguments: usize::MAX,
        raises: Some(&[]),
        reads: &[],
        objects: Objects::Used,
        gives: Gives::Declared,
        more: Types::NONE,
        writes: Gives::Declared,
        last_callbacks: 0,
    }
}

impl Fact {
    pub const fn since(self, minor: u32) -> Self {
        Self { versions: Versions::since(minor), ..self }
    }

    pub const fn before(self, minor: u32) -> Self {
        Self { versions: Versions::before(minor), ..self }
    }

    pub const fn most_arguments(self, most_arguments: usize) -> Self {
        Self { most_arguments, ..self }
    }

    pub const fn raises(self, raises: &'static [(When, &'static str)]) -> Self {
        Self { raises: Some(raises), ..self }
    }

    pub const fn last_callbacks(self, last_callbacks: usize) -> Self {
        Self { last_callbacks, ..self }
    }

    pub const fn can_raise_anything(self) -> Self {
        Self { raises: None, ..self }
    }

    pub const fn reads(self, reads: &'static [(When, Read)]) -> Self {
        Self { reads, ..self }
    }

    pub const fn holds_objects(self) -> Self {
        Self { objects: Objects::Held, ..self }
    }

    pub const fn keeps_objects(self) -> Self {
        Self { objects: Objects::Kept, ..self }
    }

    pub const fn may_give(self, more: Types) -> Self {
        Self { more, ..self }
    }

    pub const fn gives(self, gives: Gives) -> Self {
        Self { gives, ..self }
    }

    pub const fn writes(self, writes: Gives) -> Self {
        Self { writes, ..self }
    }
}
