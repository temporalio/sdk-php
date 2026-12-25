use super::Facts;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use twa_ir::engine::ContextId;
use twa_ir::graph::{BlockId, End, Instruction, Line, Name, Nothing, Operand, Register, Step};
use twa_ir::questions::{At, Node, Touch, Walk, walk};
use twa_ir::values::{Cell, OUTSIDE, Owner};

const CONSTRUCTOR: &str = "::__construct";

type Place = (ContextId, Line, String);
pub type Reached = BTreeMap<Place, Option<Name>>;

pub struct Start<State> {
    pub construct: String,
    pub unknown: Option<Name>,
    pub state: State,
}

pub enum Way<State> {
    On,
    Lost,
    Over,
    As(State, Option<Name>),
    From(String, State, Option<Name>),
}

pub trait Goal {
    type State: Clone + Ord;

    fn start(&self, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<Start<Self::State>>;

    fn way(&self, _state: &Self::State, _node: &Node, _at: At<'_>, _step: &Step<Nothing>, _touch: Option<&Touch>) -> Way<Self::State> {
        Way::On
    }

    fn is_value(&self, _state: &Self::State) -> bool {
        true
    }

    fn doubt(&self, _state: &Self::State) -> Option<Name> {
        None
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool;

    fn is_reached_by_result(&self, step: &Step<Nothing>) -> bool;

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool;

    fn gives_equal_results(&self, _at: At<'_>) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact<State> {
    Start,
    Depends(Rc<Read<State>>, Node),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Read<State> {
    place: Place,
    unknown: Option<Name>,
    state: State,
}

struct Search<'a, G: Goal> {
    facts: &'a Facts<'a>,
    goal: &'a G,
    found: Reached,
    kept: BTreeSet<Fact<G::State>>,
}

impl Facts<'_> {
    pub fn influence(&self, goal: &impl Goal) -> Reached {
        let entries = self.entries();
        let mut search = Search { facts: self, goal, found: Reached::new(), kept: BTreeSet::new() };
        let mut seen = BTreeSet::new();
        let mut facts = BTreeSet::from([Fact::Start]);
        while !facts.is_empty() {
            let starts: Vec<_> = facts.iter().flat_map(|fact| entries.iter().map(|context| (*context, fact.clone()))).collect();
            seen.append(&mut facts);
            walk(&self.bound, &mut search, starts);
            facts = std::mem::take(&mut search.kept).into_iter().filter(|fact| !seen.contains(fact)).collect();
        }

        search.found
    }
}

impl<State: Default> Start<State> {
    pub fn certain(construct: impl Into<String>) -> Self {
        Self { construct: construct.into(), unknown: None, state: State::default() }
    }
}

impl<State: Clone> Read<State> {
    fn after(self: &Rc<Self>, step: &Step<Nothing>) -> Rc<Self> {
        match &step.instruction {
            Instruction::Unknown { reason, .. } => self.through(reason),
            _ => self.clone(),
        }
    }

    fn through(self: &Rc<Self>, reason: &str) -> Rc<Self> {
        if self.unknown.is_some() { self.clone() } else { self.possible(Some(reason.into())).into() }
    }

    fn possible(&self, unknown: Option<Name>) -> Self {
        Self { unknown: self.unknown.clone().or(unknown), ..self.clone() }
    }
}

fn made(step: &Step<Nothing>) -> Option<Register> {
    match &step.instruction {
        Instruction::Compute(row, operands) if row.name.ends_with(CONSTRUCTOR) => match operands.first() {
            Some(Operand::Register(object)) => Some(*object),
            _ => None,
        },
        _ => None,
    }
}

fn is_of_unknown_object(node: &Node) -> bool {
    matches!(node, Node::Cell(Cell { owner: Owner::Object(OUTSIDE), .. }))
}

impl<G: Goal> Search<'_, G> {
    fn reach(&mut self, read: &Read<G::State>) -> Vec<Fact<G::State>> {
        let doubt = read.unknown.clone().or_else(|| self.goal.doubt(&read.state));
        let unknown = self.found.entry(read.place.clone()).or_insert_with(|| doubt.clone());
        if doubt.is_none() {
            *unknown = None;
        }

        vec![]
    }
}

impl<G: Goal> Walk for Search<'_, G> {
    type Fact = Fact<G::State>;

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Fact<G::State>) -> Vec<Fact<G::State>> {
        let touch = at.site().and_then(|site| self.facts.touches.at(at.context, site));
        let Fact::Depends(read, before) = fact else {
            let read = self.goal.start(at, step, touch);
            let read = read.map(|Start { construct, unknown, state }| Rc::new(Read { place: (at.context, step.line, construct), unknown, state }));
            let first = read.into_iter().flat_map(|read| {
                let nodes = Node::results(at.context, step, touch).into_iter();

                nodes.chain(made(step).map(|object| Node::Register(at.context, object))).map(move |node| Fact::Depends(read.clone(), node))
            });

            return first.chain([Fact::Start]).collect();
        };
        if self.goal.is_value(&read.state) && self.goal.is_reached_by_step(before, at, step, touch) {
            return self.reach(read);
        }
        let is_recorded = touch.and_then(|touch| touch.effect.as_ref()).is_some_and(|effect| effect.sends.is_some());
        let results = Node::results(at.context, step, touch);
        let result = match self.goal.way(&read.state, before, at, step, touch) {
            Way::Over => return vec![],
            Way::Lost => None,
            Way::On => Some(read.after(step)),
            Way::As(state, unknown) => Some(Read { state, ..read.possible(unknown) }.into()),
            Way::From(construct, state, unknown) => Some(Read { place: (at.context, step.line, construct), state, ..read.possible(unknown) }.into()),
        };
        let result = result.filter(|_| !is_recorded);
        let nodes = before.after_step(&self.facts.bound, at, step, touch).into_iter().filter(|node| !is_of_unknown_object(node));
        let read_at = |node: Node| match &node {
            own if own == before => Some((read.clone(), node)),
            own if results.contains(own) => Some((result.clone()?, node)),
            _ => Some((read.after(step), node)),
        };

        nodes.filter_map(read_at).map(|(read, node)| Fact::Depends(read, node)).collect()
    }

    fn enter(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Fact<G::State>) -> Vec<Fact<G::State>> {
        match fact {
            Fact::Start => vec![Fact::Start],
            Fact::Depends(read, node) => node.inside(&self.facts.bound, at, step, callee).into_iter().map(|node| Fact::Depends(read.clone(), node)).collect(),
        }
    }

    fn leave(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Fact<G::State>) -> Vec<Fact<G::State>> {
        let Fact::Depends(read, node) = fact else { return vec![Fact::Start] };
        if *node == Node::Result(callee) && self.goal.is_value(&read.state) && self.goal.is_reached_by_result(step) {
            return self.reach(read);
        }

        let touch = at.site().and_then(|site| self.facts.touches.at(at.context, site));
        let changed = if *node == Node::Result(callee) { Node::results(at.context, step, touch) } else { vec![] };

        node.outside(at, step, callee).into_iter().chain(changed).map(|node| Fact::Depends(read.clone(), node)).collect()
    }

    fn end(&mut self, at: At<'_>, end: &End, next: Option<BlockId>, fact: &Fact<G::State>) -> Vec<Fact<G::State>> {
        let Fact::Depends(read, node) = fact else { return vec![Fact::Start] };
        if self.goal.is_value(&read.state) && self.goal.is_reached_by_end(node, at, end) {
            return self.reach(read);
        }
        if matches!((node, end), (Node::Cell(_), End::Suspend { .. } | End::Return(_))) {
            self.kept.insert(fact.clone());
        }

        let is_lost = |node: &Node| *node == Node::Result(at.context) && self.goal.gives_equal_results(at);

        node.after_end(at, end, next).into_iter().filter(|node| !is_lost(node)).map(|node| Fact::Depends(read.clone(), node)).collect()
    }
}
