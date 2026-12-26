use super::{Check, Step};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loop {
    pub kind: Kind,
    pub body: Vec<Step>,
    pub next: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Endless,
    While(Check),
    DoWhile(Check),
    Each(Check),
}
