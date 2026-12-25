use super::touches::{Fixed, Touches};
use super::walk::{At, Walk, walk};
use crate::context::ContextId;
use crate::graph::{BlockId, End, Line, Nothing, Site, Step};
use crate::values::{Bound, Cell, Owner};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Erased {
    pub context: ContextId,
    pub line: Line,
    pub cell: Cell,
}

#[derive(Debug, Default)]
pub struct Others {
    pub read: BTreeSet<Cell>,
    pub written: BTreeMap<Cell, BTreeSet<Option<Fixed>>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Start,
    Unseen { cell: Cell, is_guarded: bool },
    Erased(Erased),
}

struct Search<'a> {
    touches: &'a Touches,
    others: &'a Others,
    conditions: &'a BTreeMap<Site, BTreeSet<Cell>>,
    found: BTreeSet<Erased>,
}

impl Others {
    pub fn new(touches: &Touches, contexts: impl IntoIterator<Item = ContextId>) -> Self {
        let mut others = Self::default();
        for touch in contexts.into_iter().flat_map(|context| touches.of(context)) {
            others.read.extend(touch.read.iter().cloned());
            if let Some(reached) = &touch.written {
                let fixed = touch.fixed.clone().filter(|_| reached.is_whole);
                for cell in reached.cells.iter().filter(|cell| cell.key.is_some()) {
                    others.written.entry(cell.clone()).or_default().insert(fixed.clone());
                }
            }
        }

        others
    }

    fn is_guard(&self, cell: &Cell) -> bool {
        self.read.contains(cell) && !self.written.contains_key(cell)
    }
}

pub fn erased(bound: &Bound, touches: &Touches, start: ContextId, others: &Others, conditions: &BTreeMap<Site, BTreeSet<Cell>>) -> BTreeSet<Erased> {
    let mut search = Search { touches, others, conditions, found: BTreeSet::new() };
    walk(bound, &mut search, [(start, Fact::Start)]);

    search.found
}

impl Walk for Search<'_> {
    type Fact = Fact;

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Fact) -> Vec<Fact> {
        let site = at.site();
        if let Fact::Erased(erased) = fact
            && site.and_then(|site| self.conditions.get(&site)).is_some_and(|cells| cells.contains(&erased.cell))
        {
            self.found.insert(erased.clone());
        }
        let Some(touch) = site.and_then(|site| self.touches.at(at.context, site)) else { return vec![fact.clone()] };
        let written = touch.written.as_ref();
        let is_guarding = written.is_some_and(|reached| reached.is_whole && reached.cells.iter().any(|cell| self.others.is_guard(cell)));
        match fact {
            Fact::Start => vec![Fact::Start],
            Fact::Erased(_) if is_guarding => vec![],
            Fact::Erased(_) => vec![fact.clone()],
            Fact::Unseen { cell, is_guarded } => {
                let is_read = touch.read.contains(cell) || matches!(cell.owner, Owner::Object(site) if touch.given.contains(&site));
                let Some(reached) = written.filter(|reached| reached.cells.contains(cell)) else {
                    let next = Fact::Unseen { cell: cell.clone(), is_guarded: *is_guarded || is_guarding };

                    return if is_read { vec![] } else { vec![next] };
                };
                let is_same = self.others.written.get(cell).is_some_and(|values| values.iter().eq([&touch.fixed]));
                let is_erased = reached.is_certain && reached.is_whole && touch.fixed.is_some() && !is_same && !is_guarded;

                is_erased.then(|| Fact::Erased(Erased { context: at.context, line: step.line, cell: cell.clone() })).into_iter().collect()
            }
        }
    }

    fn enter(&mut self, _: At<'_>, _: &Step<Nothing>, _: ContextId, fact: &Fact) -> Vec<Fact> {
        vec![fact.clone()]
    }

    fn leave(&mut self, _: At<'_>, _: &Step<Nothing>, _: ContextId, fact: &Fact) -> Vec<Fact> {
        vec![fact.clone()]
    }

    fn end(&mut self, at: At<'_>, end: &End, _: Option<BlockId>, fact: &Fact) -> Vec<Fact> {
        let Some(wait) = self.touches.wait(at.context, at.place.block).filter(|wait| matches!(end, End::Suspend { .. }) && !wait.is_of_routine) else {
            return vec![fact.clone()];
        };
        if *fact != Fact::Start {
            return vec![];
        }
        let is_known = |cell: &Cell| wait.sites.iter().filter_map(|site| self.conditions.get(site)).any(|cells| cells.contains(cell));
        let unseen = self.others.written.keys().filter(|cell| !is_known(cell)).map(|cell| Fact::Unseen { cell: cell.clone(), is_guarded: false });

        unseen.chain([Fact::Start]).collect()
    }
}
