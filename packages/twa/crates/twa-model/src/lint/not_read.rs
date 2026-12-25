use super::unread::{Seen, Unread};
use super::{Owner, Places};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter, Result};
use twa_ir::engine::ContextId;
use twa_ir::graph::{LIBRARY, Line, Name};
use twa_ir::value::Links;
use twa_ir::values::LEFT_OUT;

const CALLS: [&str; 10] = ["Call", "Callable", "Instantiation", "Stub", LIBRARY, LEFT_OUT, "include", "include_once", "require", "require_once"];

type Place = (Name, Line);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRead {
    pub cause: Name,
    pub places: BTreeSet<Place>,
    pub calls: BTreeMap<Name, BTreeSet<Place>>,
}

impl NotRead {
    fn new(cause: Name) -> Self {
        Self { cause, places: BTreeSet::new(), calls: BTreeMap::new() }
    }
}

impl Display for NotRead {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        let (file, line) = self.places.first().expect("a cause has a place");
        write!(formatter, "{}: {file}:{line}", self.cause)?;
        if self.places.len() > 1 {
            write!(formatter, " and {} more", self.places.len() - 1)?;
        }

        match self.calls.values().map(BTreeSet::len).sum() {
            0 => Ok(()),
            1 => write!(formatter, ", 1 call on its result"),
            count => write!(formatter, ", {count} calls on its result"),
        }
    }
}

pub(super) fn joined(all: impl IntoIterator<Item = NotRead>) -> Vec<NotRead> {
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

pub(super) fn of(places: &Places<'_>, seen: &Seen<'_>, links: &Links) -> Vec<NotRead> {
    let place = |unread: &Unread| places.of_project(unread.spot.context, unread.spot.line);
    let mut all = vec![];
    for (number, unread) in seen.calls().filter(|(_, unread)| CALLS.contains(&&*unread.kind)) {
        let Some(own) = place(unread) else { continue };
        let roots = seen.roots(number, links, &|unread| place(unread).is_some());
        for root in roots.iter().chain([&number].into_iter().filter(|_| roots.is_empty())) {
            let cause = seen.get(*root);
            let calls = if *root == number { BTreeMap::new() } else { BTreeMap::from([(unread.cause.clone(), BTreeSet::from([own.clone()]))]) };
            all.push(NotRead { cause: cause.cause.clone(), places: place(cause).into_iter().collect(), calls });
        }
    }

    joined(all)
}

impl Places<'_> {
    fn of_project(&self, context: ContextId, line: Line) -> Option<Place> {
        let callers = self.asked.ways.to(context)?.into_iter().rev().map(|caller| (caller.context, caller.line));
        for (context, line) in std::iter::once((context, line)).chain(callers) {
            match self.owner(context) {
                Owner::Project(path) => return Some((path, line)),
                Owner::Sdk => return None,
                Owner::Package | Owner::Made => {}
            }
        }

        None
    }
}
