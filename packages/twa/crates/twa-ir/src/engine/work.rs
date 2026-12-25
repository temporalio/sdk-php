use crate::context::ContextId;
use crate::graph::BlockId;
use crate::hash::{Map, Set};
use std::collections::BTreeSet;
use std::hash::Hash;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Node {
    pub(super) context: ContextId,
    pub(super) rank: usize,
    pub(super) block: BlockId,
}

#[derive(Debug)]
pub struct Work<Fact> {
    pub(super) current: Option<Node>,
    pub(super) starts: BTreeSet<ContextId>,
    queue: BTreeSet<Node>,
    readers: Map<Fact, Set<Node>>,
}

impl<Fact> Default for Work<Fact> {
    fn default() -> Self {
        Self { current: None, starts: BTreeSet::new(), queue: BTreeSet::new(), readers: Map::default() }
    }
}

impl<Fact: Eq + Hash> Work<Fact> {
    pub fn start(&mut self, context: ContextId) {
        self.starts.insert(context);
    }

    pub fn read(&mut self, fact: Fact) {
        if let Some(reader) = self.current {
            self.readers.entry(fact).or_default().insert(reader);
        }
    }

    pub fn wake(&mut self, fact: &Fact) {
        self.queue.extend(self.readers.get(fact).into_iter().flatten());
    }

    pub(super) fn is_empty(&self) -> bool {
        self.queue.is_empty() && self.starts.is_empty()
    }

    pub(super) fn push(&mut self, node: Node) {
        self.queue.insert(node);
    }

    pub(super) fn pop(&mut self) -> Option<Node> {
        let context = self.queue.last()?.context;
        let node = *self.queue.range(Node { context, rank: 0, block: 0 }..).next()?;
        self.queue.remove(&node);

        Some(node)
    }
}
