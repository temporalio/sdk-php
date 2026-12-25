use super::Asked;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use twa_ir::engine::ContextId;
use twa_ir::graph::{BlockId, End, Instruction, Line, Name, Nothing, Step};
use twa_ir::questions::{At, Node, Touch, Walk, walk};
use twa_ir::values::{Cell, OUTSIDE, Owner};

pub(super) type Place = (ContextId, Line, String);
pub(super) type Reached = BTreeMap<Place, Option<Name>>;

pub(super) trait Goal {
    fn start(&self, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<String>;

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool;

    fn is_reached_by_result(&self, step: &Step<Nothing>) -> bool;

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Start,
    Depends(Rc<Read>, Node),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Read {
    place: Place,
    unknown: Option<Name>,
}

struct Search<'a, G> {
    asked: &'a Asked,
    goal: &'a G,
    found: Reached,
    kept: BTreeSet<Fact>,
}

pub(super) fn influence(asked: &Asked, entries: &[ContextId], goal: &impl Goal) -> Reached {
    let mut search = Search { asked, goal, found: Reached::new(), kept: BTreeSet::new() };
    let mut seen = BTreeSet::new();
    let mut facts = BTreeSet::from([Fact::Start]);
    while !facts.is_empty() {
        let starts: Vec<_> = facts.iter().flat_map(|fact| entries.iter().map(|context| (*context, fact.clone()))).collect();
        seen.append(&mut facts);
        walk(&asked.bound, &mut search, starts);
        facts = std::mem::take(&mut search.kept).into_iter().filter(|fact| !seen.contains(fact)).collect();
    }

    search.found
}

impl Read {
    fn after(self: &Rc<Self>, step: &Step<Nothing>) -> Rc<Self> {
        match &step.instruction {
            Instruction::Unknown { reason, .. } => self.through(reason),
            _ => self.clone(),
        }
    }

    fn through(self: &Rc<Self>, reason: &str) -> Rc<Self> {
        if self.unknown.is_some() { self.clone() } else { Self { unknown: Some(reason.into()), ..(**self).clone() }.into() }
    }
}

fn is_of_unknown_object(node: &Node) -> bool {
    matches!(node, Node::Cell(Cell { owner: Owner::Object(OUTSIDE), .. }))
}

impl<G> Search<'_, G> {
    fn reach(&mut self, read: &Read) -> Vec<Fact> {
        let unknown = self.found.entry(read.place.clone()).or_insert_with(|| read.unknown.clone());
        if read.unknown.is_none() {
            *unknown = None;
        }

        vec![]
    }
}

impl<G: Goal> Walk for Search<'_, G> {
    type Fact = Fact;

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Fact) -> Vec<Fact> {
        let touch = at.site().and_then(|site| self.asked.touches.at(at.context, site));
        let Fact::Depends(read, before) = fact else {
            let start = step.into.zip(self.goal.start(at, step, touch));
            let first = start.map(|(into, construct)| {
                let read = Read { place: (at.context, step.line, construct), unknown: None };

                Fact::Depends(read.into(), Node::Register(at.context, into))
            });

            return first.into_iter().chain([Fact::Start]).collect();
        };
        if self.goal.is_reached_by_step(before, at, step, touch) {
            return self.reach(read);
        }
        let is_recorded = touch.and_then(|touch| touch.effect.as_ref()).is_some_and(|effect| effect.sends.is_some());
        let result = step.into.map(|into| Node::Register(at.context, into));
        let nodes = before
            .after_step(&self.asked.bound, at, step, touch)
            .into_iter()
            .filter(|node| !(is_recorded && Some(node) == result.as_ref() || is_of_unknown_object(node)));

        let read_at = |node: &Node| match node {
            node if Some(node) == result.as_ref() => read.after(step),
            node if node == before => read.clone(),
            _ => read.after(step),
        };

        nodes.map(|node| Fact::Depends(read_at(&node), node)).collect()
    }

    fn enter(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Fact) -> Vec<Fact> {
        match fact {
            Fact::Start => vec![Fact::Start],
            Fact::Depends(read, node) => node.inside(&self.asked.bound, at, step, callee).into_iter().map(|node| Fact::Depends(read.clone(), node)).collect(),
        }
    }

    fn leave(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Fact) -> Vec<Fact> {
        let Fact::Depends(read, node) = fact else { return vec![Fact::Start] };
        if *node == Node::Result(callee) && self.goal.is_reached_by_result(step) {
            return self.reach(read);
        }

        node.outside(at, step, callee).map(|node| Fact::Depends(read.clone(), node)).into_iter().collect()
    }

    fn end(&mut self, at: At<'_>, end: &End, next: Option<BlockId>, fact: &Fact) -> Vec<Fact> {
        let Fact::Depends(read, node) = fact else { return vec![Fact::Start] };
        if self.goal.is_reached_by_end(node, at, end) {
            return self.reach(read);
        }
        if matches!((node, end), (Node::Cell(_), End::Suspend { .. } | End::Return(_))) {
            self.kept.insert(fact.clone());
        }

        node.after_end(at, end, next).into_iter().map(|node| Fact::Depends(read.clone(), node)).collect()
    }
}
