use super::unread::{Seen, Unread};
use crate::facts::{Facts, Owner};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::{LIBRARY, Line};
use twa_ir::value::Links;
use twa_ir::values::LEFT_OUT;

const CALLS: [&str; 10] = ["Call", "Callable", "Instantiation", "Stub", LIBRARY, LEFT_OUT, "include", "include_once", "require", "require_once"];

type Place = (String, Line);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRead {
    pub cause: String,
    pub places: BTreeSet<Place>,
    pub calls: BTreeMap<String, BTreeSet<Place>>,
}

impl NotRead {
    fn new(cause: String) -> Self {
        Self { cause, places: BTreeSet::new(), calls: BTreeMap::new() }
    }
}

pub fn joined(all: impl IntoIterator<Item = NotRead>) -> Vec<NotRead> {
    let mut causes = BTreeMap::new();
    for one in all {
        let known = causes.entry(one.cause.clone()).or_insert_with(|| NotRead::new(one.cause));
        known.places.extend(one.places);
        for (call, places) in one.calls {
            known.calls.entry(call).or_default().extend(places);
        }
    }

    causes.into_values().collect()
}

pub(super) fn not_read(facts: &Facts<'_>, seen: &Seen<'_>, links: &Links) -> Vec<NotRead> {
    let place = |unread: &Unread| facts.place_in_the_project(unread.spot.context, unread.spot.line);
    let mut all = vec![];
    for (number, unread) in seen.calls().filter(|(_, unread)| CALLS.contains(&&*unread.kind)) {
        let Some(own) = place(unread) else { continue };
        let roots = seen.roots(number, links, &|unread| place(unread).is_some());
        for root in roots.iter().chain([&number].into_iter().filter(|_| roots.is_empty())) {
            let cause = seen.get(*root);
            let calls = if *root == number { BTreeMap::new() } else { BTreeMap::from([(unread.cause.to_string(), BTreeSet::from([own.clone()]))]) };
            all.push(NotRead { cause: cause.cause.to_string(), places: place(cause).into_iter().collect(), calls });
        }
    }

    joined(all)
}

impl Facts<'_> {
    fn place_in_the_project(&self, context: ContextId, line: Line) -> Option<Place> {
        let callers = self.ways.to(context)?.into_iter().rev().map(|caller| (caller.context, caller.line));
        for (context, line) in std::iter::once((context, line)).chain(callers) {
            match self.owner(context) {
                Owner::Project(path) => return Some((path.to_string(), line)),
                Owner::Sdk => return None,
                Owner::Package | Owner::Made => {}
            }
        }

        None
    }
}
