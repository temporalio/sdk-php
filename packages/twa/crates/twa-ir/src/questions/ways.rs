use crate::context::ContextId;
use crate::graph::{Creation, FunctionId, Instruction, Line, Name};
use crate::values::{Bound, BoundRoutine, CallSite};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const UNKNOWN: &str = "code that is not known";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub context: ContextId,
    pub line: Line,
    pub unknown: Option<Name>,
}

#[derive(Debug, Default)]
pub struct Ways {
    callers: BTreeMap<ContextId, Option<Caller>>,
}

type Next = (ContextId, Option<Caller>);

impl Ways {
    pub fn new(bound: &Bound, entries: &[FunctionId], is_hidden: impl Fn(&BoundRoutine, CallSite) -> bool) -> Self {
        let contexts = (0..).map(ContextId).zip(bound.routines());
        let entries = contexts.filter(|(_, own)| entries.contains(&own.key.function));

        Self::default().after(bound, entries.map(|(context, _)| (context, None)).collect(), is_hidden, can_call)
    }

    pub fn of_callbacks(bound: &Bound, starts: impl IntoIterator<Item = ContextId>) -> Self {
        Self::default().after(bound, starts.into_iter().map(|context| (context, None)).collect(), |_, _| false, |own, _, next| is_callback(own, next))
    }

    pub fn with_lost(self, bound: &Bound, is_hidden: impl Fn(&BoundRoutine, CallSite) -> bool) -> Self {
        let Some(entry) = self.callers.iter().find(|(_, caller)| caller.is_none()).map(|(context, _)| *context) else { return self };
        let caller = Caller { context: entry, line: bound.routine(entry).routine.blocks[0].line, unknown: Some(UNKNOWN.into()) };
        let callees: BTreeSet<_> = bound.routines().flat_map(callees).collect();
        let is_lost = |(context, own): &(ContextId, &BoundRoutine)| !callees.contains(context) && own.key.apart.is_none();
        let lost = (0..).map(ContextId).zip(bound.routines()).filter(is_lost).map(|(context, _)| context);
        let lost = lost.map(|context| (context, Some(caller.clone()))).collect();

        self.after(bound, lost, is_hidden, can_call)
    }

    fn after(
        mut self,
        bound: &Bound,
        mut known: VecDeque<Next>,
        is_hidden: impl Fn(&BoundRoutine, CallSite) -> bool,
        can_call: impl Fn(&BoundRoutine, CallSite, &BoundRoutine) -> bool,
    ) -> Self {
        let mut possible = VecDeque::new();
        while let Some((context, caller)) = known.pop_front().or_else(|| possible.pop_front()) {
            if self.callers.contains_key(&context) {
                continue;
            }
            self.callers.insert(context, caller);
            let own = bound.routine(context);
            known.extend(called(context, own, &is_hidden));
            possible.extend(outside(bound, context, |own, site, next| can_call(own, site, next) && !is_hidden(own, site)));
        }

        self
    }

    pub fn contexts(&self) -> impl Iterator<Item = ContextId> {
        self.callers.keys().copied()
    }

    pub fn to(&self, context: ContextId) -> Option<Vec<Caller>> {
        let mut caller = self.callers.get(&context)?.clone();
        let mut way = vec![];
        while let Some(own) = caller {
            caller = self.callers[&own.context].clone();
            way.push(own);
        }
        way.reverse();

        Some(way)
    }
}

fn callees(own: &BoundRoutine) -> impl Iterator<Item = ContextId> {
    let sites = own.calls.values().chain(own.defaults.values()).chain(own.outside.values());

    sites.flatten().chain(&own.started_by_lost).copied()
}

fn line_at(own: &BoundRoutine, site: CallSite) -> Line {
    let block = &own.routine.blocks[site.block];

    block.steps.get(site.step).map_or(block.line, |step| step.line)
}

fn can_call(own: &BoundRoutine, site: CallSite, next: &BoundRoutine) -> bool {
    match own.routine.blocks[site.block].steps.get(site.step).map(|step| &step.instruction) {
        Some(Instruction::Unknown { .. } | Instruction::Call(..)) => true,
        Some(Instruction::Compute(..)) => is_callback(own, next),
        _ => false,
    }
}

pub(super) fn is_callback(own: &BoundRoutine, next: &BoundRoutine) -> bool {
    next.key.class.is_none() || is_method_value(own, next.key.function)
}

fn is_method_value(own: &BoundRoutine, function: FunctionId) -> bool {
    own.routine.blocks.iter().flat_map(|block| &block.steps).any(|step| match &step.instruction {
        Instruction::New(Creation::Method { targets, .. }) => targets.iter().any(|(_, target)| *target == function),
        _ => false,
    })
}

fn called(context: ContextId, own: &BoundRoutine, is_hidden: impl Fn(&BoundRoutine, CallSite) -> bool) -> Vec<Next> {
    let calls = own.calls.iter().chain(&own.defaults).filter(|(site, _)| !is_hidden(own, **site));
    let next = calls.flat_map(|(site, contexts)| contexts.iter().map(|next| (*next, Caller { context, line: line_at(own, *site), unknown: None })));

    next.map(|(next, caller)| (next, Some(caller))).collect()
}

fn outside(bound: &Bound, context: ContextId, can_call: impl Fn(&BoundRoutine, CallSite, &BoundRoutine) -> bool) -> Vec<Next> {
    let own = bound.routine(context);
    let caller = |site: CallSite| {
        let step = own.routine.blocks[site.block].steps.get(site.step);
        let unknown = step.and_then(|step| if let Instruction::Unknown { reason, .. } = &step.instruction { Some(reason.clone()) } else { None });

        Caller { context, line: line_at(own, site), unknown: Some(unknown.unwrap_or_else(|| UNKNOWN.into())) }
    };

    let all = own.outside.iter().flat_map(|(site, contexts)| contexts.iter().map(|next| (*site, *next)));
    let seen = all.filter(|(site, next)| can_call(own, *site, bound.routine(*next)));
    let known = seen.map(|(site, next)| (next, Some(caller(site))));
    let lost = own.started_by_lost.iter().map(|next| (*next, Some(Caller { context, line: own.routine.blocks[0].line, unknown: Some(UNKNOWN.into()) })));

    known.chain(lost).collect()
}
