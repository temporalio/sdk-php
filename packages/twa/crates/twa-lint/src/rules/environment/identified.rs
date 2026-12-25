use super::compared::Compared;
use crate::facts::{Goal, Identity, Start, Way, construct, is_an_identity, way_of_an_identity};
use twa_ir::graph::{End, Instruction, Name, Nothing, Step};
use twa_ir::questions::{At, Node, Touch};

const KEY: &str = "the number of an object as an array key";

pub struct Identified<'a>(pub Compared<'a>);

impl Goal for Identified<'_> {
    type State = Identity;

    fn start(&self, _: At<'_>, step: &Step<Nothing>, _: Option<&Touch>) -> Option<Start<Identity>> {
        match &step.instruction {
            Instruction::Compute(row, _) if is_an_identity(&row.name) => Some(Start::certain(construct(&row.name))),
            _ => None,
        }
    }

    fn way(&self, state: &Identity, node: &Node, at: At<'_>, step: &Step<Nothing>, _: Option<&Touch>) -> Way<Identity> {
        way_of_an_identity(*state, node, at, step)
    }

    fn doubt(&self, state: &Identity) -> Option<Name> {
        matches!(state, Identity::Key | Identity::Item).then(|| KEY.into())
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        self.0.is_reached_by_step(node, at, step, touch)
    }

    fn is_reached_by_result(&self, step: &Step<Nothing>) -> bool {
        self.0.is_reached_by_result(step)
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        self.0.is_reached_by_end(node, at, end)
    }
}
