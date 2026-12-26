use crate::graph::{FunctionId, Graph};
use crate::kind::Infection;
use crate::texts::Texts;
use std::collections::{BTreeMap, BTreeSet};

pub struct Program {
    pub graph: Graph,
    pub own: Vec<FunctionId>,
    pub workflows: Workflows,
    pub infected: BTreeMap<FunctionId, Infection>,
    pub texts: Texts,
}

pub struct Workflows {
    pub count: usize,
    pub roots: BTreeMap<FunctionId, BTreeSet<FunctionId>>,
}

impl Program {
    pub fn is_own(&self, function: FunctionId) -> bool {
        self.own.binary_search(&function).is_ok()
    }

    pub fn infected_functions(&self) -> Vec<FunctionId> {
        self.infected.keys().copied().collect()
    }
}
