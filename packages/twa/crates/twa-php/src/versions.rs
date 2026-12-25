use std::ops::{BitAnd, BitOr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versions(u8);

impl Versions {
    pub const FIRST: u32 = 2;
    pub const LAST: u32 = 6;
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self::since(Self::FIRST);

    pub const fn since(minor: u32) -> Self {
        let mut versions = 0;
        let mut own = Self::FIRST;
        while own <= Self::LAST {
            if own >= minor {
                versions |= 1 << (own - Self::FIRST);
            }
            own += 1;
        }

        Self(versions)
    }

    pub const fn before(minor: u32) -> Self {
        Self(Self::ALL.0 & !Self::since(minor).0)
    }

    pub const fn only(minor: u32) -> Self {
        Self(Self::since(minor).0 & Self::before(minor + 1).0)
    }

    pub fn of(minors: impl Iterator<Item = u32>) -> Self {
        minors.fold(Self::NONE, |versions, minor| versions | Self::only(minor))
    }

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl BitAnd for Versions {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl BitOr for Versions {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
