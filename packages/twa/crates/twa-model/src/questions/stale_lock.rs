use super::{Asked, Found};
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::questions::{Locks, outdated};
use twa_ir::value::Source;
use twa_ir::values::{Cell, Owner};

const MUTEX: &str = "Temporal\\Workflow\\Mutex";
const LOCK: &str = "lock";
const UNLOCK: &str = "unlock";
const MESSAGE: &str = "The code reads the data before it gets the lock, and the locked code changes the data. A different call can change the data between.";

pub fn found(asked: &Asked) -> Vec<Found> {
    let locks = Locks { taken: methods(asked, LOCK), freed: methods(asked, UNLOCK) };
    if locks.taken.is_empty() {
        return vec![];
    }
    let shared = shared(asked);
    let entries = asked.main.iter().chain(&asked.handlers).copied();
    let outdated = outdated(&asked.bound, &asked.touches, entries, &shared, &locks);
    let construct = |name| if let Some(name) = name { format!("${name} before the lock") } else { "condition before the lock".into() };

    outdated.into_iter().map(|old| Found::new(old.context, old.line, construct(old.name), "stale lock", MESSAGE)).collect()
}

fn methods(asked: &Asked, name: &str) -> BTreeSet<ContextId> {
    let contexts = (0..).map(ContextId).zip(asked.bound.routines());

    contexts.filter(|(_, own)| own.key.class.as_deref() == Some(MUTEX) && &*own.routine.name == name).map(|(context, _)| context).collect()
}

fn shared(asked: &Asked) -> BTreeSet<Cell> {
    let own: BTreeSet<_> = asked.in_handlers.contexts().map(|context| asked.bound.routine(context).key.function).collect();
    let contexts = (0..).map(ContextId).take(asked.bound.routines().count());
    let stored: BTreeSet<_> = contexts
        .flat_map(|context| asked.touches.of(context))
        .filter(|touch| touch.written.as_ref().is_some_and(|reached| !reached.cells.is_empty()))
        .flat_map(|touch| &touch.stored)
        .collect();
    let is_shared = |cell: &&Cell| match &cell.owner {
        Owner::Object(site) => !own.contains(&site.function) || stored.contains(site),
        Owner::Given(origin) => matches!(origin.source, Source::Field(..)),
    };

    asked.others.written.keys().filter(is_shared).cloned().collect()
}
