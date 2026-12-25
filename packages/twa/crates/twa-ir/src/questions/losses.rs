use super::goes_on::goes_on;
use super::unused::{is_only_returned, is_unused};
use super::ways::is_callback;
use crate::context::ContextId;
use crate::graph::{Instruction, Line, Name, Nothing, Row, Step};
use crate::values::{Bound, BoundRoutine, CallSite};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loss {
    pub context: ContextId,
    pub line: Line,
    pub callee: ContextId,
    pub start: Name,
    pub is_certain: bool,
}

type Given = BTreeMap<ContextId, Name>;

pub fn losses(bound: &Bound, is_start: impl Fn(&str) -> bool, keeps: impl Fn(&str) -> bool, drops: impl Fn(&str) -> bool) -> Vec<Loss> {
    let given = given(bound, is_start, &keeps);
    let mut losses = vec![];
    for (context, own) in (0..).map(ContextId).zip(bound.routines()) {
        let is_lost = |step: &Step<Nothing>| step.into.is_none_or(|into| is_unused(&own.routine, into)) && passes(step, &keeps);
        let is_dropped = |step: &Step<Nothing>| row(step).is_some_and(|row| drops(&row.name));
        let calls = own.calls.iter().filter(|(place, _)| is_lost(step(own, **place))).map(|(place, callees)| (place, callees.iter().copied().collect()));
        let callbacks = own.outside.iter().filter(|(place, _)| own.routine.blocks[place.block].steps.get(place.step).is_some_and(is_dropped));
        let callbacks = callbacks.map(|(place, all)| (place, all.iter().copied().filter(|next| is_callback(own, bound.routine(*next))).collect()));
        for (place, callees) in calls.chain(callbacks).filter(|(place, _): &(_, Vec<_>)| goes_on(&own.routine, place.block)) {
            let is_certain = callees.iter().all(|callee| given.contains_key(callee));
            if let Some((callee, start)) = callees.iter().find_map(|callee| given.get_key_value(callee)) {
                losses.push(Loss { context, line: step(own, *place).line, callee: *callee, start: start.clone(), is_certain });
            }
        }
    }

    losses
}

fn given(bound: &Bound, is_start: impl Fn(&str) -> bool, keeps: impl Fn(&str) -> bool) -> Given {
    let mut given = Given::new();
    loop {
        let before = given.len();
        for (context, own) in (0..).map(ContextId).zip(bound.routines()).filter(|(_, own)| !own.routine.is_coroutine) {
            if given.contains_key(&context) {
                continue;
            }
            if let Some(start) = started(own, &is_start).or_else(|| passed(own, &given, &keeps)) {
                given.insert(context, start);
            }
        }
        if given.len() == before {
            return given;
        }
    }
}

fn started(own: &BoundRoutine, is_start: impl Fn(&str) -> bool) -> Option<Name> {
    own.routine.blocks.iter().flat_map(|block| &block.steps).find_map(|step| {
        let start = row(step).filter(|row| is_start(&row.name))?;

        step.into.filter(|into| is_only_returned(&own.routine, *into)).map(|_| start.name.clone())
    })
}

fn passed(own: &BoundRoutine, given: &Given, keeps: impl Fn(&str) -> bool) -> Option<Name> {
    own.calls.iter().find_map(|(place, callees): (_, &BTreeSet<_>)| {
        let step = step(own, *place);
        let start = callees.iter().find_map(|callee| given.get(callee)).filter(|_| passes(step, &keeps))?;

        step.into.filter(|into| is_only_returned(&own.routine, *into)).map(|_| start.clone())
    })
}

fn passes(step: &Step<Nothing>, keeps: impl Fn(&str) -> bool) -> bool {
    row(step).is_none_or(|row| !keeps(&row.name))
}

fn step(own: &BoundRoutine, place: CallSite) -> &Step<Nothing> {
    &own.routine.blocks[place.block].steps[place.step]
}

fn row(step: &Step<Nothing>) -> Option<&Row> {
    if let Instruction::Compute(row, _) = &step.instruction { Some(row) } else { None }
}
