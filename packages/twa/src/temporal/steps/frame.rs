use super::link::Variable;
use crate::graph::FunctionId;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameId(pub usize);

pub type Key = (FrameId, u32, &'static str, usize);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Root(FunctionId),
    Call {
        at: Key,
        function: FunctionId,
        creator: Option<FrameId>,
    },
    Aside {
        function: FunctionId,
        object: usize,
        creator: Option<FrameId>,
    },
}

pub struct Frame {
    pub function: FunctionId,
    pub object: usize,
    pub shared: BTreeMap<String, Variable>,
}
