mod call;
pub(super) mod choose;
mod compute;
mod creation;
mod fallback;
mod global;
pub mod graph;
mod step;
mod widen;

use super::sound::{Proof, Watch};
use crate::Report;
use crate::engine::object::Function;
use crate::host::Library;
use crate::value::{Cell, Name};
use graph::Graph;
use std::collections::BTreeSet;
use std::rc::Rc;
use twa_ir::engine::ContextId;
use twa_php::index::Index;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Result {
    Known,
    Unknown,
    Hole,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub form: &'static str,
    pub result: Result,
    pub line: u32,
    pub reason: String,
}

type Owner = (usize, Option<Name>);

#[derive(Default)]
pub(super) struct State {
    pub(super) graph: Option<Rc<Graph>>,
    pub(super) first: usize,
    pub(super) findings: Vec<Finding>,
    pub(super) entering: BTreeSet<ContextId>,
    written: Vec<Cell>,
    pub is_compiled_call: bool,
    pub is_forwarded: bool,
    is_copy: bool,
    unknown_steps: usize,
    name: Option<Name>,
    owners: Vec<(Rc<Function>, Owner)>,
    pub(super) watch: Watch,
    pub(super) outside: Vec<u8>,
    pub(super) prelude: std::ops::Range<usize>,
    pub(super) at: Option<(graph::Place, usize)>,
}

pub fn first() -> usize {
    super::native::language().functions.len()
}

pub fn run(source: &[u8], path: &str, library: &dyn Library, index: &Index) -> (Report, Vec<Finding>) {
    let state = State { graph: Graph::of(index, path).map(Rc::new), ..State::default() };

    let (report, state) = super::run_with(source, path, library, state);

    (report, state.findings)
}

pub fn prove(source: &[u8], path: &str, library: &dyn Library, graph: Option<Rc<Graph>>, outside: Vec<u8>) -> (Report, Proof) {
    let known = graph.clone();
    let (report, state) = super::run_with(source, path, library, State { graph, outside, ..State::default() });
    let mut proof = state.watch.proof;
    if let Some(graph) = known {
        proof.is_analysed = true;
        proof.counts = graph.facts.counts.clone();
    }

    (report, proof)
}
