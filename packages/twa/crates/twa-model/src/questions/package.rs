use super::influence::{Goal, influence};
use super::{Asked, Packages};
use std::collections::BTreeSet;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Instruction, Line, Nothing, Step};
use twa_ir::questions::{At, Node, Reading, Touch};

struct Leaves<'a> {
    packages: Packages<'a>,
}

pub fn left(asked: &Asked, packages: Packages<'_>) -> BTreeSet<(ContextId, Line, String)> {
    let is_in_package = |reading: &Reading| gives_a_value(reading.read) && packages(reading.context);
    if !asked.reads.found.iter().any(is_in_package) {
        return BTreeSet::new();
    }

    influence(asked, &asked.entries(), &Leaves { packages }).into_keys().collect()
}

pub fn gives_a_value(read: Read) -> bool {
    matches!(read, Read::Clock | Read::Random | Read::Input)
}

impl Goal for Leaves<'_> {
    fn start(&self, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<String> {
        let Instruction::Compute(row, _) = &step.instruction else { return None };
        let is_read = touch?.effect.as_ref()?.reads.iter().any(|read| gives_a_value(*read));

        (is_read && (self.packages)(at.context)).then(|| row.name.to_string())
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        let is_read = matches!((node, touch), (Node::Cell(cell), Some(touch)) if touch.reads(cell, step));

        !(self.packages)(at.context) && (node.is_used(at.context, step) || is_read)
    }

    fn is_reached_by_result(&self, _: &Step<Nothing>) -> bool {
        false
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        !(self.packages)(at.context) && node.is_at_end(at.context, end)
    }
}
