use super::bring::{Brought, all, own_parameter};
use super::walk::walk;
use super::{CallId, Cause, Colour, FunctionId, Link, Mark, Marks, Spread};
use std::collections::BTreeSet;

pub struct Undecided<'s, 'g, O> {
    pub spread: &'s Spread<'g>,
    pub is_own: O,
}

impl<O: Fn(FunctionId) -> bool> Undecided<'_, '_, O> {
    pub fn calls_below(&self, root: FunctionId) -> Vec<CallId> {
        let graph = self.spread.graph;
        let mut seen = BTreeSet::from([root]);
        let mut next = vec![root];
        let mut calls = vec![];
        while let Some(function) = next.pop() {
            for id in graph.calls_of(function) {
                if (self.is_own)(function) {
                    calls.push(*id);
                }
                if self.spread.trusts(*id) {
                    continue;
                }
                let called = self.called_by(*id).into_iter();
                next.extend(called.filter(|called| (self.is_own)(*called) && seen.insert(*called)));
            }
        }
        calls.sort_unstable();
        calls
    }

    pub fn causes(&self, call: CallId) -> Vec<Cause> {
        if self.spread.is_red(call) || self.spread.trusts(call) {
            return vec![];
        }
        let brought = all(self.spread.graph, &self.spread.possible, call);
        let undecided = brought.into_iter().filter(|brought| self.starts(*brought));
        undecided.map(|(_, cause)| cause).collect()
    }

    pub fn possible_without(&self, infected: &[FunctionId], trusted: &BTreeSet<CallId>) -> Marks {
        walk(self.spread.graph, infected, |call, mark, cause| {
            let is_trusted = trusted.contains(&call) && self.starts((mark, cause));
            !is_trusted && self.spread.permits(call, mark)
        })
    }

    fn called_by(&self, id: CallId) -> Vec<FunctionId> {
        let call = self.spread.graph.call(id);
        let mut called = call.target.functions.clone();
        for function in &call.target.functions {
            for link in self.spread.possible.of(*function) {
                let value = own_parameter(link).and_then(|it| call.argument(it.position));
                called.extend(value.into_iter().flat_map(|value| &value.functions));
            }
        }
        called
    }

    fn starts(&self, (mark, cause): Brought) -> bool {
        let has_an_earlier_start = |link: Link| {
            !matches!(link.mark, Mark::Calls(_))
                && (self.is_own)(link.function)
                && self.spread.colour(link.function) != Colour::Red
        };
        match (mark, cause) {
            (Mark::Calls(_), _) | (_, Cause::Infected) => false,
            (_, Cause::Here(_)) => true,
            (_, Cause::Called(_, link) | Cause::Given { given: link, .. }) => {
                !has_an_earlier_start(link)
            }
        }
    }
}
