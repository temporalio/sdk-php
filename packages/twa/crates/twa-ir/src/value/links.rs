use super::{Origin, Origins, Source};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct Links {
    links: BTreeMap<Source, BTreeMap<Origin, BTreeSet<Origin>>>,
}

impl Links {
    pub(crate) fn add(&mut self, to: &Origin, from: &Origins) {
        if from.iter().next().is_some() {
            let own = self.links.entry(to.source.clone()).or_default().entry(to.clone()).or_default();
            own.extend(from.iter().filter(|origin| *origin != to).cloned());
        }
    }

    pub fn all_before_each(&self, origins: &Origins) -> BTreeSet<Source> {
        origins.iter().flat_map(|origin| self.all_before(origin)).map(|origin| origin.source).collect()
    }

    pub fn all_before(&self, origin: &Origin) -> BTreeSet<Origin> {
        let mut found = BTreeMap::<Source, Origins>::new();
        let mut pending = vec![origin.clone()];
        while let Some(origin) = pending.pop() {
            let own = found.entry(origin.source.clone()).or_default();
            let before = own.clone();
            if !own.join(&origin.clone().into()) {
                continue;
            }
            for origin in own.iter().filter(|origin| !before.has(origin)) {
                for (to, from) in self.links.get(&origin.source).into_iter().flatten() {
                    let Some(rest) = origin.after(to) else { continue };
                    pending.extend(from.iter().map(|before| before.with(&rest)));
                }
            }
        }

        found.values().flat_map(Origins::iter).cloned().collect()
    }
}
