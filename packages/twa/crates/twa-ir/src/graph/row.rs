use super::{Constant, Name};

pub type Fold = fn(&[Constant]) -> Option<Constant>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    Same,
    NotSame,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    ElementOf,
    ItemAt,
    Not,
    Truth,
    Copy,
    Change,
    List,
    Map,
    Item,
    Claim,
    Other,
}

impl Meaning {
    pub fn is_copy(self) -> bool {
        matches!(self, Self::Copy | Self::Change)
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub number: usize,
    pub name: Name,
    pub meaning: Meaning,
    pub fold: Option<Fold>,
    pub can_throw: bool,
}
