mod claims;
mod finding;
mod not_read;
mod unread;
mod written;

use crate::facts::{Entries, Facts};
use crate::rules::RULES;
use claims::{Claimed, Claims};
use finding::Places;
use std::collections::BTreeMap;
use twa_ir::values::Engine;
use twa_php::bind::Bind;
use twa_php::index::Index;
use twa_temporal::entry::{QUERY, VALIDATOR, entries, handlers, start};
use twa_temporal::library::Library;
use twa_temporal::workflow::Workflow;
use unread::Seen;

pub use finding::Finding;
pub use not_read::NotRead;
pub use not_read::joined;

pub struct Report {
    pub findings: Vec<Finding>,
    pub not_read: Vec<NotRead>,
}

impl Report {
    pub fn of(index: &Index, workflow: &Workflow) -> Self {
        let bind = Bind::new(index, &Library::AnyRun);
        let main = start(&bind, workflow);
        let [signals, updates] = workflow.messages();
        let handlers = handlers(&bind, &[signals, updates, (QUERY, &workflow.queries)]);
        let started = entries(&bind, workflow, main, &handlers);
        let mut engine = Engine::new(&bind, &started);
        let of_kind = |kind| handlers.iter().filter(|handler| handler.kind == kind).map(|handler| handler.function).collect();
        let entries = Entries {
            started,
            main,
            handlers: handlers.iter().map(|handler| handler.function).collect(),
            queries: of_kind(QUERY),
            validators: of_kind(VALIDATOR),
        };
        let facts = Facts::new(&bind, &mut engine, workflow, entries);
        let seen = engine.ask(Seen::new(&bind));
        let claims = engine.ask(Claims::default());
        let places = Places { facts: &facts, claimed: Claimed { claims, facts: &facts, links: engine.links() } };

        Self { findings: findings(&places), not_read: not_read::not_read(&facts, &seen, engine.links()) }
    }
}

fn findings(places: &Places<'_>) -> Vec<Finding> {
    let mut findings = BTreeMap::new();
    for rule in RULES {
        for finding in rule.check(places.facts).into_iter().filter_map(|found| places.finding(&rule.definition(), found)) {
            let known = findings.entry(finding.place()).or_insert_with(|| finding.clone());
            if finding.rank() < known.rank() {
                *known = finding;
            }
        }
    }

    findings.into_values().collect()
}
