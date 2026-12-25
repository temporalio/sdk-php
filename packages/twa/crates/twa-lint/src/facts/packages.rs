use super::{Facts, Goal, Start};
use std::collections::BTreeSet;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Instruction, Line, Nothing, Step};
use twa_ir::questions::{At, Node, Reading, Touch};

pub(super) type Left = BTreeSet<(ContextId, Line, String)>;

struct Leaves<'a>(&'a Facts<'a>);

impl Facts<'_> {
    pub(super) fn stays_in_a_package(&self, reading: &Reading) -> bool {
        let is_left = || self.left.get_or_init(|| self.influence(&Leaves(self)).into_keys().collect()).contains(&key(reading));

        gives_a_value(reading.read) && self.is_in_a_package(reading.context) && !is_left()
    }
}

fn key(reading: &Reading) -> (ContextId, Line, String) {
    (reading.context, reading.line, reading.row.to_string())
}

fn gives_a_value(read: Read) -> bool {
    matches!(read, Read::Clock | Read::Random | Read::Input)
}

impl Goal for Leaves<'_> {
    type State = ();

    fn start(&self, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<Start<()>> {
        let Instruction::Compute(row, _) = &step.instruction else { return None };
        let is_read = touch?.effect.as_ref()?.reads.iter().any(|read| gives_a_value(*read));

        (is_read && self.0.is_in_a_package(at.context)).then(|| Start::certain(&*row.name))
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        let is_read = matches!((node, touch), (Node::Cell(cell), Some(touch)) if touch.reads(cell, step));

        !self.0.is_in_a_package(at.context) && (node.is_used(at.context, step) || is_read)
    }

    fn is_reached_by_result(&self, _: &Step<Nothing>) -> bool {
        false
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        !self.0.is_in_a_package(at.context) && node.is_at_end(at.context, end)
    }
}
