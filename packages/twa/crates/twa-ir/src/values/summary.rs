use super::held::Held;
use crate::graph::Key;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub(super) struct Summary {
    pub(super) read: BTreeSet<Key>,
    pub(super) escaped: Option<BTreeSet<Key>>,
    pub(super) written: Option<BTreeSet<Key>>,
}

impl Summary {
    pub(super) fn hidden() -> Self {
        Self { read: BTreeSet::new(), escaped: Some(BTreeSet::new()), written: Some(BTreeSet::new()) }
    }

    pub(super) fn is_unseen(&self, key: &Key) -> bool {
        !self.read.contains(key) && self.escaped.as_ref().is_none_or(|written| written.contains(key))
    }

    pub(super) fn read(&mut self, key: &Key, held: &Held) {
        if !held.written.contains(key) {
            self.read.insert(key.clone());
        }
    }

    pub(super) fn escape(&mut self, written: &BTreeSet<Key>) {
        keep_common(&mut self.escaped, written);
    }
}

pub(super) fn keep_common(own: &mut Option<BTreeSet<Key>>, other: &BTreeSet<Key>) {
    match own {
        Some(own) => own.retain(|key| other.contains(key)),
        None => *own = Some(other.clone()),
    }
}
