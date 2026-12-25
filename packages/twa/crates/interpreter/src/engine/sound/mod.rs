mod cover;
mod effects;
mod exact;
mod facts;
mod print;
mod real;
mod watch;
mod writes;

use crate::engine::bound::graph::Graph;
pub use exact::Counts;
pub use facts::Facts;
use twa_php::index::Index;
pub(super) use watch::Watch;

#[derive(Clone, Debug)]
pub struct Violation {
    pub claim: &'static str,
    pub line: u32,
    pub place: String,
    pub detail: String,
}

#[derive(Debug, Default)]
pub struct Proof {
    pub violation: Option<Violation>,
    pub steps: u64,
    pub counts: Counts,
    pub is_analysed: bool,
}

pub fn text(index: &Index, path: &str) -> String {
    Graph::of(index, path).map(|graph| graph.facts.text(&graph.contexts)).unwrap_or_default()
}
