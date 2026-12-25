use super::depends::Node;
use super::touches::Touches;
use super::walk::{At, Walk, walk};
use crate::context::ContextId;
use crate::graph::{BlockId, End, Instruction, Line, Name, Nothing, Step};
use crate::questions::joins::Join;
use crate::values::{Bound, Cell, Owner};
use std::collections::BTreeSet;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Outdated {
    pub context: ContextId,
    pub line: Line,
    pub name: Option<Name>,
    pub cell: Cell,
}

#[derive(Debug, Default)]
pub struct Locks {
    pub taken: BTreeSet<ContextId>,
    pub freed: BTreeSet<ContextId>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Start,
    Known { node: Node, from: Rc<Outdated>, is_before_lock: bool },
}

struct Search<'a> {
    bound: &'a Bound,
    touches: &'a Touches,
    shared: &'a BTreeSet<Cell>,
    locks: &'a Locks,
    found: BTreeSet<Outdated>,
}

pub fn outdated(bound: &Bound, touches: &Touches, starts: impl IntoIterator<Item = ContextId>, shared: &BTreeSet<Cell>, locks: &Locks) -> BTreeSet<Outdated> {
    let mut search = Search { bound, touches, shared, locks, found: BTreeSet::new() };
    walk(bound, &mut search, starts.into_iter().map(|context| (context, Fact::Start)));

    search.found
}

impl Search<'_> {
    fn first_reads(&self, at: At<'_>, step: &Step<Nothing>) -> Vec<Fact> {
        let touch = at.site().and_then(|site| self.touches.at(at.context, site)).filter(|_| matches!(step.instruction, Instruction::Load(..)));
        let cells = touch.into_iter().flat_map(|touch| &touch.read).filter(|cell| self.shared.contains(cell));
        let known = cells.zip(step.into.into_iter().cycle()).map(|(cell, into)| Fact::Known {
            node: Node::Register(at.context, into),
            from: Rc::new(Outdated { context: at.context, line: step.line, name: None, cell: cell.clone() }),
            is_before_lock: false,
        });

        known.chain([Fact::Start]).collect()
    }
}

impl Walk for Search<'_> {
    type Fact = Fact;

    fn is_closed(&self, callee: ContextId) -> bool {
        self.locks.taken.contains(&callee) || self.locks.freed.contains(&callee)
    }

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Fact) -> Vec<Fact> {
        let Fact::Known { node, from, is_before_lock } = fact else { return self.first_reads(at, step) };
        let callees = || at.own.calls.get(&at.place).into_iter().flatten();
        if callees().any(|callee| self.is_closed(*callee)) {
            let is_before_lock = callees().any(|callee| self.locks.taken.contains(callee));

            return vec![Fact::Known { node: node.clone(), from: from.clone(), is_before_lock }];
        }
        let touch = at.site().and_then(|site| self.touches.at(at.context, site));
        let is_used = *is_before_lock && node.is_used(at.context, step);
        if let Some(touch) = touch {
            if touch.written.as_ref().is_some_and(|reached| reached.cells.contains(&from.cell)) {
                if *is_before_lock && (is_used || node.is_test()) {
                    self.found.insert((**from).clone());
                }

                return vec![];
            }
            let is_given = matches!(from.cell.owner, Owner::Object(site) if touch.given.contains(&site));
            if *is_before_lock && (is_given || touch.read.contains(&from.cell)) {
                return vec![];
            }
        }
        let mut nodes = node.after_step(self.bound, at, step, touch);
        if is_used {
            nodes.push(Node::Test(at.context, Join::Never));
        }
        let known = nodes.into_iter().map(|next| {
            let name = match &next {
                Node::Slot(context, slot) if next != *node && *context == at.context => Some(at.own.routine.slots[*slot].clone()),
                _ => None,
            };
            let from = match name {
                Some(name) => Rc::new(Outdated { context: at.context, line: step.line, name: Some(name), cell: from.cell.clone() }),
                None => from.clone(),
            };

            Fact::Known { node: next, from, is_before_lock: *is_before_lock }
        });

        known.collect()
    }

    fn enter(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Fact) -> Vec<Fact> {
        let Fact::Known { node, from, is_before_lock } = fact else { return vec![Fact::Start] };
        let nodes = node.inside(self.bound, at, step, callee).into_iter();

        nodes.map(|node| Fact::Known { node, from: from.clone(), is_before_lock: *is_before_lock }).collect()
    }

    fn leave(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Fact) -> Vec<Fact> {
        let Fact::Known { node, from, is_before_lock } = fact else { return vec![Fact::Start] };
        let node = node.outside(at, step, callee);

        node.map(|node| Fact::Known { node, from: from.clone(), is_before_lock: *is_before_lock }).into_iter().collect()
    }

    fn end(&mut self, at: At<'_>, end: &End, next: Option<BlockId>, fact: &Fact) -> Vec<Fact> {
        let Fact::Known { node, from, is_before_lock } = fact else { return vec![Fact::Start] };
        let mut nodes = node.after_end(at, end, next);
        if *is_before_lock && node.is_at_end(at.context, end) && !matches!(end, End::Return(_)) {
            nodes.push(Node::Test(at.context, Join::Never));
        }
        let from = |next: &Node| match next {
            Node::Test(..) if next != node && !is_before_lock => {
                Rc::new(Outdated { context: at.context, line: at.line(), name: None, cell: from.cell.clone() })
            }
            _ => from.clone(),
        };

        nodes.into_iter().map(|node| Fact::Known { from: from(&node), node, is_before_lock: *is_before_lock }).collect()
    }
}
