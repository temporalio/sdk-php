use super::proof::Proof;
use super::walk::walk;
use super::{FunctionId, Graph, Link, Mark, Marks};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Red,
    PossiblyRed,
    NotKnown,
    Green,
}

pub struct Spread {
    pub proven: Marks,
    pub possible: Marks,
}

pub fn spread(graph: &Graph, infected: &[FunctionId]) -> Spread {
    let proof = Proof::new(graph, infected);
    Spread {
        proven: walk(graph, infected, |call, mark| proof.has(call, mark)),
        possible: walk(graph, infected, |_, _| true),
    }
}

impl Spread {
    pub fn colour(&self, function: FunctionId) -> Colour {
        let red = Link {
            function,
            mark: Mark::Red,
        };
        let not_known = Link {
            function,
            mark: Mark::NotKnown,
        };
        if self.proven.has(red) {
            Colour::Red
        } else if self.possible.has(red) {
            Colour::PossiblyRed
        } else if self.possible.has(not_known) {
            Colour::NotKnown
        } else {
            Colour::Green
        }
    }
}
