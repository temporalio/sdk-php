use super::proof::Proof;
use super::walk::walk;
use super::{CallId, FunctionId, Graph, Link, Mark, Marks};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Colour {
    Red,
    PossiblyRed,
    NotKnown,
    Green,
}

pub struct Spread<'g> {
    pub graph: &'g Graph,
    pub proven: Marks,
    pub possible: Marks,
    proof: Proof<'g>,
}

pub fn spread<'g>(graph: &'g Graph, infected: &[FunctionId]) -> Spread<'g> {
    let proof = Proof::new(graph, infected);
    Spread {
        graph,
        proven: walk(graph, infected, |call, mark, _| proof.has(call, mark)),
        possible: walk(graph, infected, |_, _, _| true),
        proof,
    }
}

impl Spread<'_> {
    pub fn colour(&self, function: FunctionId) -> Colour {
        self.colour_with(&self.possible, function)
    }

    pub fn colour_with(&self, possible: &Marks, function: FunctionId) -> Colour {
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
        } else if possible.has(red) {
            Colour::PossiblyRed
        } else if possible.has(not_known) {
            Colour::NotKnown
        } else {
            Colour::Green
        }
    }

    pub fn is_red(&self, call: CallId) -> bool {
        self.proof.has(call, Mark::Red)
    }
}
