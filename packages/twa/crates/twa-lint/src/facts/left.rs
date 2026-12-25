use super::{Facts, Goal, Start};
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Instruction, Line, Name, Nothing, Step};
use twa_ir::questions::{At, Node, Reading, Touch};

type Place = (ContextId, Line, Name);

pub(super) struct Left(BTreeSet<(ContextId, Line, String)>);

struct Leaves<I> {
    starts: BTreeSet<Place>,
    is_inside: I,
}

impl Left {
    pub fn has(&self, reading: &Reading) -> bool {
        self.0.contains(&(reading.context, reading.line, reading.row.to_string()))
    }
}

impl Facts<'_> {
    pub(super) fn left<'r>(&self, readings: impl Iterator<Item = &'r Reading>, is_inside: impl Fn(At<'_>) -> bool) -> Left {
        let starts = readings.map(|reading| (reading.context, reading.line, reading.row.clone())).collect();

        Left(self.influence(&Leaves { starts, is_inside }).into_keys().collect())
    }
}

impl<I: Fn(At<'_>) -> bool> Goal for Leaves<I> {
    type State = ();

    fn start(&self, at: At<'_>, step: &Step<Nothing>, _: Option<&Touch>) -> Option<Start<()>> {
        let Instruction::Compute(row, _) = &step.instruction else { return None };

        self.starts.contains(&(at.context, step.line, row.name.clone())).then(|| Start::certain(&*row.name))
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        let is_read = matches!((node, touch), (Node::Cell(cell), Some(touch)) if touch.reads(cell, step));

        !(self.is_inside)(at) && (node.is_used(at.context, step) || is_read)
    }

    fn is_reached_by_result(&self, _: &Step<Nothing>) -> bool {
        false
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        !(self.is_inside)(at) && node.is_at_end(at.context, end)
    }
}
