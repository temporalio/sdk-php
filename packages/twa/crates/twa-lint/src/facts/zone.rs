use super::{Facts, Owner};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::{FunctionId, Instruction, Line, Name, Nothing, Site, Step};
use twa_ir::questions::{Caller, Ways};
use twa_ir::values::{Bound, BoundRoutine};

pub struct Zone {
    ways: Ways,
    callers: BTreeMap<ContextId, Option<Caller>>,
    functions: BTreeSet<FunctionId>,
    pub(super) readers: BTreeSet<ContextId>,
}

pub struct Act {
    pub context: ContextId,
    pub line: Line,
    pub construct: String,
    pub unknown: Option<Name>,
}

impl Zone {
    pub(super) fn new(bound: &Bound, callers: BTreeMap<ContextId, Option<Caller>>, readers: BTreeSet<ContextId>) -> Self {
        let ways = Ways::of_callbacks(bound, callers.keys().copied());
        let functions = ways.contexts().map(|context| bound.routine(context).key.function).collect();

        Self { ways, callers, functions, readers }
    }

    pub fn starts(&self) -> impl Iterator<Item = ContextId> {
        self.callers.keys().copied()
    }

    pub fn contexts(&self) -> impl Iterator<Item = ContextId> {
        self.ways.contexts()
    }

    pub fn has(&self, function: FunctionId) -> bool {
        self.functions.contains(&function)
    }
}

impl Facts<'_> {
    pub fn way_in(&self, zone: &Zone, context: ContextId) -> Option<Vec<Caller>> {
        let inside = zone.ways.to(context)?;
        let start = inside.first().map_or(context, |caller| caller.context);
        let Some(caller) = &zone.callers[&start] else { return Some(inside) };
        let mut way = self.ways.to(caller.context)?;
        way.push(caller.clone());
        way.extend(inside);

        Some(way)
    }
}

impl Facts<'_> {
    pub fn leave_the_sdk(&self, way: &mut Vec<Caller>) -> Option<Name> {
        let is_sdk = |caller: &Caller| matches!(self.owner(caller.context), Owner::Sdk);
        let last = way.iter().rposition(|caller| !is_sdk(caller))?;
        let called = way.drain(last + 1..).next()?;

        self.title(called.context)
    }
}

pub(super) fn steps(own: &BoundRoutine) -> impl Iterator<Item = (&Step<Nothing>, Site)> {
    own.routine.blocks.iter().zip(&own.sites).flat_map(|(block, sites)| block.steps.iter().zip(sites.iter().copied()))
}

pub(super) fn row(step: &Step<Nothing>) -> Option<&str> {
    if let Instruction::Compute(row, _) = &step.instruction { Some(&row.name) } else { None }
}
