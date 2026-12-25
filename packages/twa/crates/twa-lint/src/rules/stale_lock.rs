use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::Name;
use twa_ir::questions::{Locks, outdated};
use twa_ir::value::Source;
use twa_ir::values::{Cell, Owner};

const MUTEX: &str = "Temporal\\Workflow\\Mutex";
const LOCK: &str = "lock";
const UNLOCK: &str = "unlock";

pub struct StaleLock;

impl Rule for StaleLock {
    fn definition(&self) -> Definition {
        Definition {
            code: "stale-lock",
            reason: "stale lock",
            message: "The code reads the data before it gets the lock, and the locked code changes the data. A different call can change the data between.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let locks = Locks { taken: methods(facts, LOCK), freed: methods(facts, UNLOCK) };
        if locks.taken.is_empty() {
            return vec![];
        }
        let outdated = outdated(&facts.bound, &facts.touches, facts.entries(), &shared(facts), &locks);

        outdated.into_iter().map(|old| Found::in_code(old.context, old.line, construct(old.name))).collect()
    }
}

fn construct(name: Option<Name>) -> String {
    name.map_or_else(|| "condition before the lock".into(), |name| format!("${name} before the lock"))
}

fn methods(facts: &Facts<'_>, name: &str) -> BTreeSet<ContextId> {
    let contexts = (0..).map(ContextId).zip(facts.bound.routines());

    contexts.filter(|(_, own)| own.key.class.as_deref() == Some(MUTEX) && &*own.routine.name == name).map(|(context, _)| context).collect()
}

fn shared(facts: &Facts<'_>) -> BTreeSet<Cell> {
    let own: BTreeSet<_> = facts.in_handlers.contexts().map(|context| facts.bound.routine(context).key.function).collect();
    let contexts = (0..).map(ContextId).take(facts.bound.routines().count());
    let stored: BTreeSet<_> = contexts
        .flat_map(|context| facts.touches.of(context))
        .filter(|touch| touch.written.as_ref().is_some_and(|reached| !reached.cells.is_empty()))
        .flat_map(|touch| &touch.stored)
        .collect();
    let is_shared = |cell: &&Cell| match &cell.owner {
        Owner::Object(site) => !own.contains(&site.function) || stored.contains(site),
        Owner::Given(origin) => matches!(origin.source, Source::Field(..)),
    };

    facts.others.written.keys().filter(is_shared).cloned().collect()
}
