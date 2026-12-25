use super::super::{Goal, Start, Way};
use super::uses::Uses;
use twa_ir::context::ContextId;
use twa_ir::graph::{End, Instruction, Name, Nothing, Step};
use twa_ir::questions::{At, Node, Touch};

pub struct Question<'a> {
    pub name: &'a Name,
    pub uses: Uses,
    pub entries: Vec<ContextId>,
}

impl Question<'_> {
    fn is_neutral(&self, at: At<'_>) -> bool {
        at.site().is_some_and(|site| self.uses.neutral.contains(&(at.context, site)))
    }

    fn is_the_value(&self, node: &Node) -> bool {
        match node {
            Node::Cell(cell) => self.uses.cells.contains(cell),
            Node::Slot(context, slot) => self.uses.slots.contains(&(*context, *slot)),
            _ => false,
        }
    }
}

impl Goal for Question<'_> {
    type State = ();

    fn start(&self, at: At<'_>, _: &Step<Nothing>, _: Option<&Touch>) -> Option<Start<()>> {
        let is_asked = at.site().is_some_and(|site| self.uses.asked.contains(&(at.context, site)));

        is_asked.then(|| Start::certain(&**self.name))
    }

    fn way(&self, (): &(), node: &Node, at: At<'_>, _: &Step<Nothing>, _: Option<&Touch>) -> Way<()> {
        if self.is_the_value(node) {
            return Way::Over;
        }

        if self.is_neutral(at) { Way::Lost } else { Way::On }
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        if self.is_the_value(node) || self.is_neutral(at) {
            return false;
        }
        let is_used = node.is_test() || node.is_used(at.context, step) || matches!((node, touch), (Node::Cell(cell), Some(touch)) if touch.reads(cell, step));

        is_used
            && match &step.instruction {
                Instruction::Unknown { .. } => true,
                Instruction::Compute(..) => touch.and_then(|touch| touch.effect.as_ref()).is_some_and(|effect| !effect.is_pure()),
                Instruction::Store(..) | Instruction::Bind(..) | Instruction::Unset(_) => {
                    node.is_test() || touch.and_then(|touch| touch.written.as_ref()).is_some_and(|written| !written.cells.is_empty())
                }
                _ => false,
            }
    }

    fn is_reached_by_result(&self, step: &Step<Nothing>) -> bool {
        !matches!(step.instruction, Instruction::Call(..))
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        let goes_out = match end {
            End::Suspend { .. } | End::Throw(_) | End::Exit(_) => true,
            End::Return(_) => self.entries.contains(&at.context),
            End::Jump(_) | End::Branch { .. } => false,
        };

        goes_out && !self.is_the_value(node) && (node.is_test() || node.is_at_end(at.context, end))
    }

    fn gives_equal_results(&self, at: At<'_>) -> bool {
        self.uses.neutral_ends.contains(&(at.context, at.place.block))
    }
}
