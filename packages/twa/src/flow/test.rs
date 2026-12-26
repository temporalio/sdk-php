use super::{Name, Step};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub test: Test,
    pub then: Vec<Step>,
    pub otherwise: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub line: u32,
    pub check: Option<Check>,
    pub body: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub steps: Vec<Step>,
    pub test: Test,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Test {
    Ask(Question),
    Both(Box<Test>, Box<Check>),
    Either(Box<Test>, Box<Check>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub key: String,
    pub reads: Reads,
    pub answer: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    pub names: Vec<Name>,
    pub calls: Vec<u32>,
}

impl Test {
    pub fn has_steps(&self) -> bool {
        match self {
            Self::Ask(_) => false,
            Self::Both(first, second) | Self::Either(first, second) => {
                first.has_steps() || !second.steps.is_empty() || second.test.has_steps()
            }
        }
    }
}
