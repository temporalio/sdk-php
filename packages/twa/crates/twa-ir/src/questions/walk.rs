use crate::context::ContextId;
use crate::graph::{BlockId, End, Instruction, Line, Nothing, Site, Step};
use crate::values::{Bound, BoundRoutine, CallSite};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub struct At<'a> {
    pub context: ContextId,
    pub own: &'a BoundRoutine,
    pub place: CallSite,
}

pub trait Walk {
    type Fact: Clone + Ord;

    fn is_closed(&self, callee: ContextId) -> bool {
        let _ = callee;

        false
    }

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Self::Fact) -> Vec<Self::Fact>;

    fn enter(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Self::Fact) -> Vec<Self::Fact>;

    fn leave(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Self::Fact) -> Vec<Self::Fact>;

    fn end(&mut self, at: At<'_>, end: &End, next: Option<BlockId>, fact: &Self::Fact) -> Vec<Self::Fact>;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge<Fact> {
    context: ContextId,
    start: Fact,
    place: CallSite,
    fact: Fact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Exit {
    Returned,
    Raised,
}

type Start<Fact> = (ContextId, Fact);
type Exits<Fact> = BTreeSet<(Exit, Fact)>;

struct Search<'a, W: Walk> {
    bound: &'a Bound,
    walk: &'a mut W,
    seen: BTreeSet<Edge<W::Fact>>,
    pending: Vec<Edge<W::Fact>>,
    callers: BTreeMap<Start<W::Fact>, BTreeSet<Edge<W::Fact>>>,
    exits: BTreeMap<Start<W::Fact>, Exits<W::Fact>>,
}

impl At<'_> {
    pub fn site(&self) -> Option<Site> {
        self.own.sites[self.place.block].get(self.place.step).copied()
    }

    pub fn line(&self) -> Line {
        let block = &self.own.routine.blocks[self.place.block];

        block.steps.get(self.place.step).map_or(block.line, |step| step.line)
    }
}

pub fn walk<W: Walk>(bound: &Bound, walk: &mut W, starts: impl IntoIterator<Item = (ContextId, W::Fact)>) {
    let mut search = Search { bound, walk, seen: BTreeSet::new(), pending: vec![], callers: BTreeMap::new(), exits: BTreeMap::new() };
    for (context, fact) in starts {
        search.start(context, fact);
    }
    while let Some(edge) = search.pending.pop() {
        search.follow(&edge);
    }
}

impl<W: Walk> Search<'_, W> {
    fn start(&mut self, context: ContextId, fact: W::Fact) {
        self.add(Edge { context, start: fact.clone(), place: CallSite { block: 0, step: 0 }, fact });
    }

    fn add(&mut self, edge: Edge<W::Fact>) {
        if self.seen.insert(edge.clone()) {
            self.pending.push(edge);
        }
    }

    fn go(&mut self, from: &Edge<W::Fact>, place: CallSite, facts: Vec<W::Fact>) {
        for fact in facts {
            self.add(Edge { place, fact, ..from.clone() });
        }
    }

    fn follow(&mut self, edge: &Edge<W::Fact>) {
        let bound = self.bound;
        let own = bound.routine(edge.context);
        let at = At { context: edge.context, own, place: edge.place };
        let block = &own.routine.blocks[edge.place.block];
        if own.raises.contains(&edge.place) {
            self.raise(edge, edge.fact.clone());
        }
        let Some(step) = block.steps.get(edge.place.step) else { return self.end(edge, at, &block.end) };
        let next = CallSite { step: edge.place.step + 1, ..edge.place };
        let callees = own.calls.get(&edge.place);
        let is_passed = callees.is_none_or(|callees| callees.iter().any(|callee| self.walk.is_closed(*callee)));
        if is_passed || !matches!(step.instruction, Instruction::Call(..)) {
            let facts = self.walk.step(at, step, &edge.fact);
            self.go(edge, next, facts);
        }
        for callee in callees.into_iter().flatten() {
            if self.walk.is_closed(*callee) {
                continue;
            }
            for fact in self.walk.enter(at, step, *callee, &edge.fact) {
                let key = (*callee, fact.clone());
                self.callers.entry(key.clone()).or_default().insert(edge.clone());
                self.start(*callee, fact);
                for (exit, fact) in self.exits.get(&key).cloned().unwrap_or_default() {
                    self.leave(edge, *callee, exit, &fact);
                }
            }
        }
    }

    fn leave(&mut self, caller: &Edge<W::Fact>, callee: ContextId, exit: Exit, fact: &W::Fact) {
        let own = self.bound.routine(caller.context);
        let at = At { context: caller.context, own, place: caller.place };
        let step = &own.routine.blocks[caller.place.block].steps[caller.place.step];
        let facts = self.walk.leave(at, step, callee, fact);
        match exit {
            Exit::Returned => self.go(caller, CallSite { step: caller.place.step + 1, ..caller.place }, facts),
            Exit::Raised => facts.into_iter().for_each(|fact| self.raise(caller, fact)),
        }
    }

    fn raise(&mut self, edge: &Edge<W::Fact>, fact: W::Fact) {
        match self.bound.routine(edge.context).routine.blocks[edge.place.block].handler {
            Some(handler) => self.go(edge, CallSite { block: handler, step: 0 }, vec![fact]),
            None => self.exit(edge, Exit::Raised, fact),
        }
    }

    fn exit(&mut self, edge: &Edge<W::Fact>, exit: Exit, fact: W::Fact) {
        let key = (edge.context, edge.start.clone());
        if self.exits.entry(key.clone()).or_default().insert((exit, fact.clone())) {
            for caller in self.callers.get(&key).cloned().unwrap_or_default() {
                self.leave(&caller, edge.context, exit, &fact);
            }
        }
    }

    fn end(&mut self, edge: &Edge<W::Fact>, at: At<'_>, end: &End) {
        for next in end.successors() {
            let facts = self.walk.end(at, end, Some(next), &edge.fact);
            self.go(edge, CallSite { block: next, step: 0 }, facts);
        }
        for fact in if end.successors().is_empty() { self.walk.end(at, end, None, &edge.fact) } else { vec![] } {
            match end {
                End::Return(_) => self.exit(edge, Exit::Returned, fact),
                End::Throw(_) => self.raise(edge, fact),
                End::Jump(_) | End::Branch { .. } | End::Suspend { .. } | End::Exit(_) => {}
            }
        }
    }
}
