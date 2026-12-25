use crate::graph::{Block, End, FunctionId, Instruction, LateForm, Operand, Reach, Routine, Step};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

pub const VISITS: u64 = 40_000;
pub const LEFT_OUT: &str = "Body";

#[derive(Clone, Debug, Default)]
pub(super) struct Limits {
    pub(super) left_out: BTreeSet<FunctionId>,
    pub(super) is_wide: bool,
    is_last: bool,
    turns: u32,
}

impl Limits {
    pub(super) fn visits(&self, visits: u64) -> Option<u64> {
        (!self.is_last).then_some(visits)
    }

    pub(super) fn tighten(&mut self, visits: &BTreeMap<FunctionId, u64>, entries: &BTreeSet<FunctionId>) {
        let is_open = |function: &FunctionId| !entries.contains(function) && !self.left_out.contains(function);
        let mut heavy: Vec<_> = visits.iter().filter(|(function, _)| is_open(function)).map(|(function, count)| (Reverse(*count), *function)).collect();
        heavy.sort_unstable();
        let of_entries: u64 = entries.iter().filter_map(|entry| visits.get(entry)).sum();
        self.is_last = heavy.is_empty();
        self.is_wide |= self.is_last || of_entries * 2 > visits.values().sum();
        self.left_out.extend(heavy.into_iter().take(1 << self.turns.min(16)).map(|(_, function)| function));
        self.turns += 1;
    }
}

pub(super) fn without_body<Late: LateForm>(routine: &Routine<Late>) -> Routine<Late> {
    let line = routine.blocks[0].line;
    let reason = format!("the body of {}, it needs too much work", routine.name);
    let instruction = Instruction::Unknown { kind: LEFT_OUT.into(), reason: reason.as_str().into(), reach: Reach::Frame };
    let steps = vec![Step { into: Some(0), instruction, line }];
    let block = Block { steps, end: End::Return(Operand::Register(0)), line, handler: None, error: None, abandon: None };

    Routine { registers: 1, blocks: vec![block], ..routine.clone() }
}
