use super::Step;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub parameters: Vec<Parameter>,
    pub captured: Vec<Captured>,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub is_shared: bool,
    pub takes_the_rest: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Captured {
    pub name: String,
    pub is_shared: bool,
}
