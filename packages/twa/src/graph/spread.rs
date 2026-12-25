use super::bring::all;
use super::proof::Proof;
use super::walk::walk;
use super::{CallId, Cause, FunctionId, Graph, Link, Mark, Marks};
use std::collections::BTreeSet;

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
    spread_without(graph, infected, BTreeSet::new())
}

pub fn spread_without<'g>(
    graph: &'g Graph,
    infected: &[FunctionId],
    trusted: BTreeSet<CallId>,
) -> Spread<'g> {
    let proof = Proof::new(graph, infected, trusted);
    Spread {
        graph,
        proven: walk(graph, infected, |call, mark, _| proof.has(call, mark)),
        possible: walk(graph, infected, |call, mark, _| permits(&proof, call, mark)),
        proof,
    }
}

fn permits(proof: &Proof, call: CallId, mark: Mark) -> bool {
    matches!(mark, Mark::Calls(_)) || !proof.trusts(call)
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

    pub fn red_causes(&self, call: CallId) -> Vec<Cause> {
        let brought = all(self.graph, &self.proven, call).into_iter();
        let red = brought.filter(|(mark, _)| *mark == Mark::Red);
        red.map(|(_, cause)| cause).collect()
    }

    pub fn trusts(&self, call: CallId) -> bool {
        self.proof.trusts(call)
    }

    pub fn permits(&self, call: CallId, mark: Mark) -> bool {
        permits(&self.proof, call, mark)
    }
}
