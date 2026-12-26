use super::callees::{Callee, Callees};
use super::filled::Filled;
use super::written::Written;
use crate::graph::FunctionId;

pub struct Given {
    pub position: u32,
    pub value: Callees,
}

pub type Range = (u32, u32);

pub struct Site {
    pub caller: FunctionId,
    pub name: String,
    pub line: u32,
    pub range: Range,
    pub target: Callees,
    pub arguments: Vec<Given>,
    pub written: Written,
    pub filled: Filled,
}

impl Site {
    pub fn functions(&self) -> impl Iterator<Item = &Callee> {
        let values = self.arguments.iter().map(|argument| &argument.value);
        values
            .chain([&self.target])
            .flat_map(|callees| &callees.functions)
    }
}
