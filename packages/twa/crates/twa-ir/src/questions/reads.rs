use crate::context::ContextId;
use crate::effect::Read;
use crate::graph::{Instruction, Line, Name, Nothing, Site, Step};
use crate::values::{Observer, Spot, View};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reading {
    pub context: ContextId,
    pub site: Site,
    pub line: Line,
    pub row: Name,
    pub read: Read,
    pub is_certain: bool,
}

#[derive(Debug, Default)]
pub struct Reads {
    pub found: BTreeSet<Reading>,
}

impl Observer for Reads {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        let effect = view.effect(row, operands);
        let reading = |read: &Read| Reading {
            context: spot.context,
            site: spot.site,
            line: spot.line,
            row: row.name.clone(),
            read: *read,
            is_certain: !effect.can_read.contains(read),
        };

        self.found.extend(effect.reads.iter().map(reading));
    }
}
