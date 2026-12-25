use crate::graph::{Key, Site};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Writes {
    pub(super) places: BTreeSet<(Site, Option<Key>)>,
    pub(super) reaches_outside: bool,
    pub(super) suspends: bool,
}

impl Writes {
    pub(super) fn join(&mut self, other: &Self) -> bool {
        let before = (self.places.len(), self.reaches_outside, self.suspends);
        self.places.extend(other.places.iter().filter(|place| !self.places.contains(place)).cloned().collect::<Vec<_>>());
        self.reaches_outside |= other.reaches_outside;
        self.suspends |= other.suspends;

        before != (self.places.len(), self.reaches_outside, self.suspends)
    }

    pub(super) fn has(&self, site: Site, key: &Key) -> bool {
        self.places.contains(&(site, None)) || self.places.contains(&(site, Some(key.clone())))
    }
}
