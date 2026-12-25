use super::goes_on::goes_on;
use super::unused::{is_only_returned, is_unused};
use super::ways::is_callback;
use crate::context::ContextId;
use crate::graph::{Instruction, Line, Name, Nothing, Row, Step};
use crate::values::{Bound, BoundRoutine, CallSite};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loss {
    pub context: ContextId,
    pub line: Line,
    pub callee: ContextId,
    pub start: Name,
    pub is_certain: bool,
}

pub trait Results {
    fn is_of_row(&self, row: &str) -> bool;

    fn of_routine(&self, context: ContextId, own: &BoundRoutine) -> Option<Name>;

    fn keeps(&self, row: &str) -> bool;

    fn drops(&self, row: &str) -> bool;
}

type Given = BTreeMap<ContextId, Name>;

pub fn losses(bound: &Bound, results: &impl Results) -> Vec<Loss> {
    let given = given(bound, results);
    let mut losses = vec![];
    for (context, own) in (0..).map(ContextId).zip(bound.routines()) {
        let is_lost = |step: &Step<Nothing>| step.into.is_none_or(|into| is_unused(&own.routine, into)) && passes(step, results);
        let is_dropped = |step: &Step<Nothing>| row(step).is_some_and(|row| results.drops(&row.name));
        let calls = own.calls.keys().filter(|place| is_lost(step(own, **place))).map(|place| (place, called(bound, own, *place)));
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

fn given(bound: &Bound, results: &impl Results) -> Given {
    let contexts = || (0..).map(ContextId).zip(bound.routines());
    let mut given: Given = contexts().filter_map(|(context, own)| Some((context, results.of_routine(context, own)?))).collect();
    loop {
        let before = given.len();
        for (context, own) in contexts().filter(|(_, own)| !own.routine.is_coroutine) {
            if given.contains_key(&context) {
                continue;
            }
            if let Some(start) = started(own, results).or_else(|| passed(bound, own, &given, results)) {
                given.insert(context, start);
            }
        }
        if given.len() == before {
            return given;
        }
    }
}

fn started(own: &BoundRoutine, results: &impl Results) -> Option<Name> {
    own.routine.blocks.iter().flat_map(|block| &block.steps).find_map(|step| {
        let start = row(step).filter(|row| results.is_of_row(&row.name))?;

        step.into.filter(|into| is_only_returned(&own.routine, *into)).map(|_| start.name.clone())
    })
}

fn passed(bound: &Bound, own: &BoundRoutine, given: &Given, results: &impl Results) -> Option<Name> {
    own.calls.keys().find_map(|place| {
        let step = step(own, *place);
        let start = called(bound, own, *place).iter().find_map(|callee| given.get(callee)).filter(|_| passes(step, results))?;

        step.into.filter(|into| is_only_returned(&own.routine, *into)).map(|_| start.clone())
    })
}

fn called(bound: &Bound, own: &BoundRoutine, place: CallSite) -> Vec<ContextId> {
    let is_call = matches!(step(own, place).instruction, Instruction::Call(..));

    own.calls[&place].iter().copied().filter(|callee| is_call || !bound.routine(*callee).routine.is_coroutine).collect()
}

fn passes(step: &Step<Nothing>, results: &impl Results) -> bool {
    row(step).is_none_or(|row| !results.keeps(&row.name))
}

fn step(own: &BoundRoutine, place: CallSite) -> &Step<Nothing> {
    &own.routine.blocks[place.block].steps[place.step]
}

fn row(step: &Step<Nothing>) -> Option<&Row> {
    if let Instruction::Compute(row, _) = &step.instruction { Some(row) } else { None }
}
