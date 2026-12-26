use super::{CallId, Cause, FunctionId, Link, Mark, Spread};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Way = Vec<Cause>;

pub struct RedWays<'s, 'g, O> {
    pub spread: &'s Spread<'g>,
    pub is_own: O,
}

impl<O: Fn(FunctionId) -> bool> RedWays<'_, '_, O> {
    pub fn to_last_calls(&self, roots: &BTreeSet<FunctionId>) -> BTreeMap<CallId, Way> {
        let mut seen = roots.clone();
        let mut next: VecDeque<_> = roots.iter().map(|root| (*root, vec![])).collect();
        let mut ways = BTreeMap::new();
        while let Some((function, way)) = next.pop_front() {
            let calls = self.spread.graph.calls_of(function).iter();
            for call in calls.filter(|call| self.spread.is_red(**call)) {
                let with = |cause| [way.as_slice(), &[cause]].concat();
                let causes = self.spread.red_causes(*call).into_iter();
                let (steps, last): (Vec<_>, Vec<_>) =
                    causes.partition(|cause| self.enters_own_code(*cause));
                for cause in steps {
                    let called = cause.red_function().filter(|called| seen.insert(*called));
                    next.extend(called.map(|called| (called, with(cause))));
                }
                let steps_through = |cause: &Cause| self.spread.proven.steps_through(*cause);
                let nearest = last.into_iter().min_by_key(steps_through);
                if let Some(cause) = nearest.filter(|_| (self.is_own)(function)) {
                    ways.insert(*call, with(cause));
                }
            }
        }
        ways
    }

    fn enters_own_code(&self, cause: Cause) -> bool {
        cause.red_function().is_some_and(|function| {
            let red = Link {
                function,
                mark: Mark::Red,
            };
            (self.is_own)(function) && self.spread.proven.cause(red) != Some(Cause::Infected)
        })
    }
}
