use crate::engine::ContextId;
use crate::graph::{BlockId, Constant, Key, Nothing, Site, Step};
use crate::hash::Map;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Calls = BTreeMap<(ContextId, Site), BTreeSet<ContextId>>;

#[derive(Default)]
pub(super) struct Record {
    pub(super) resolved: Map<(ContextId, usize, usize), Vec<Step<Nothing>>>,
    pub(super) asked: Map<(ContextId, usize, usize), BTreeSet<Key>>,
    pub(super) calls: Calls,
    pub(super) defaults: Calls,
    pub(super) outside: Calls,
    pub(super) suspended: Calls,
    pub(super) raises: BTreeSet<(ContextId, Site)>,
    pub(super) stops: BTreeSet<(ContextId, Site)>,
    pub(super) sides: BTreeSet<(ContextId, BlockId, bool)>,
    constants: BTreeMap<(ContextId, Site), Option<Constant>>,
}

impl Record {
    pub(super) fn add_result(&mut self, context: ContextId, site: Site, constant: Option<&Constant>) {
        let own = self.constants.entry((context, site)).or_insert_with(|| constant.cloned());
        if own.as_ref() != constant {
            *own = None;
        }
    }

    pub(super) fn result(&self, context: ContextId, site: Site) -> Option<&Constant> {
        self.constants.get(&(context, site))?.as_ref()
    }
}
