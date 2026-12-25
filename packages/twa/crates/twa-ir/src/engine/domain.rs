use super::{ContextId, Flow, Form, Work};
use crate::graph::{BlockId, End, LateForm, Line, Site};
use std::hash::Hash;
use std::rc::Rc;

#[derive(Debug)]
pub struct Point<'a, Late: LateForm> {
    pub context: ContextId,
    pub flow: &'a Flow<Late>,
    pub block: BlockId,
    pub step: usize,
    pub line: Line,
}

#[derive(Debug)]
pub enum Action<'a, Late: LateForm> {
    Step(&'a Form<Late>),
    End(&'a End),
}

#[derive(Debug)]
pub struct Outcome<State> {
    pub raised: Option<State>,
    pub continues: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Jump,
    Then,
    Otherwise,
    Resume,
    Abandon,
    Return,
    Error,
}

pub trait Domain {
    type Late: LateForm;
    type State: Clone;
    type Fact: Eq + Hash;

    fn flow(&mut self, context: ContextId) -> Rc<Flow<Self::Late>>;

    fn entry(&mut self, at: Point<'_, Self::Late>, work: &mut Work<Self::Fact>) -> Self::State;

    fn step(&mut self, at: Point<'_, Self::Late>, action: Action<'_, Self::Late>, state: &mut Self::State, work: &mut Work<Self::Fact>)
    -> Outcome<Self::State>;

    fn edge(&mut self, at: Point<'_, Self::Late>, way: Way, target: Option<BlockId>, state: &Self::State, work: &mut Work<Self::Fact>) -> Option<Self::State>;

    fn join(&mut self, state: &mut Self::State, other: &Self::State, work: &mut Work<Self::Fact>) -> bool;

    fn finish(&mut self, work: &mut Work<Self::Fact>);
}

impl<Late: LateForm> Clone for Point<'_, Late> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Late: LateForm> Copy for Point<'_, Late> {}

impl<Late: LateForm> Clone for Action<'_, Late> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Late: LateForm> Copy for Action<'_, Late> {}

impl<Late: LateForm> Point<'_, Late> {
    pub fn site(&self, part: usize) -> Site {
        let short = |number: usize| u32::try_from(number).expect("fewer than 2^32 steps");

        Site { function: self.flow.function, block: short(self.block), step: short(self.step), part: short(part) }
    }
}
