use super::{End, LateForm, Name, Passing, Register, Slot, Step};

pub type BlockId = usize;
pub type Line = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FunctionId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Site {
    pub function: FunctionId,
    pub block: u32,
    pub step: u32,
    pub part: u32,
}

#[derive(Clone, Debug)]
pub struct Block<Late: LateForm> {
    pub steps: Vec<Step<Late>>,
    pub end: End,
    pub line: Line,
    pub handler: Option<BlockId>,
    pub error: Option<Register>,
    pub abandon: Option<BlockId>,
}

#[derive(Clone, Copy, Debug)]
pub struct Parameter {
    pub slot: Slot,
    pub passing: Passing,
    pub is_variadic: bool,
    pub default: Option<FunctionId>,
}

#[derive(Clone, Debug)]
pub struct Routine<Late: LateForm> {
    pub name: Name,
    pub slots: Vec<Name>,
    pub receiver: Option<Slot>,
    pub captures: Vec<Parameter>,
    pub parameters: Vec<Parameter>,
    pub is_coroutine: bool,
    pub registers: usize,
    pub blocks: Vec<Block<Late>>,
}

impl<Late: LateForm> Block<Late> {
    pub fn successors(&self) -> impl Iterator<Item = BlockId> {
        self.end.successors().into_iter().chain(self.handler).chain(self.abandon)
    }
}
