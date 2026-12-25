mod answers;
mod clients;
mod commands;
mod conditions;
mod construct;
mod destructors;
mod failures;
mod first_run;
mod globals;
mod grown;
mod handlers;
mod held;
mod identities;
mod influence;
mod kept;
mod left;
mod lost_promises;
mod moments;
mod named_calls;
mod owner;
mod packages;
mod readings;
mod side_effect;
mod state;
mod title;
mod undeclared;
mod versions;
mod zone;

use answers::Answers;
use first_run::Replay;
use handlers::{Role, is_query};
use kept::Kept;
use left::Left;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{FunctionId, Name};
use twa_ir::questions::{Others, Touches, Ways, touched};
use twa_ir::values::{Bound, Engine, Entry};
use twa_php::bind::Bind;
use twa_temporal::sdk::MessageKind;
use twa_temporal::workflow::Workflow;

pub use construct::construct;
pub use first_run::is_replaying;
pub use identities::way_of_an_identity;
pub use influence::{Goal, Reached, Start, Way};
pub use lost_promises::needs_yield;
pub use moments::Zoned;
pub use owner::Owner;
pub use twa_php::language::{Identity, is_an_identity};
pub use undeclared::Undeclared;
pub use versions::VersionUse;
pub use zone::{Act, Zone};

pub struct Entries {
    pub started: Vec<Entry>,
    pub main: FunctionId,
    pub handlers: Vec<FunctionId>,
    pub queries: Vec<FunctionId>,
    pub validators: Vec<FunctionId>,
}

pub struct Facts<'a> {
    pub bind: &'a Bind<'a>,
    pub bound: Bound,
    pub touches: Touches,
    pub ways: Ways,
    pub in_handlers: Ways,
    pub others: Others,
    pub main: Vec<ContextId>,
    pub handlers: Vec<ContextId>,
    pub side_effects: Zone,
    pub queries: Zone,
    pub validators: Zone,
    workflow: &'a Workflow,
    answers: Answers,
    only_in_queries: BTreeSet<ContextId>,
    changed: BTreeSet<Name>,
    kept: Kept,
    started: Vec<Entry>,
    replay: OnceCell<Option<Replay>>,
    left_first_run: OnceCell<Left>,
    left_packages: OnceCell<Left>,
}

impl<'a> Facts<'a> {
    pub fn new(bind: &'a Bind<'a>, engine: &mut Engine<'a, Bind<'a>>, workflow: &'a Workflow, entries: Entries) -> Self {
        let mut answers = engine.ask(Answers::default());
        let mut touches = std::mem::take(&mut answers.touches);
        touches.follow(engine.links());
        let bound = engine.bound();
        let ways = |entries: &[FunctionId]| Ways::new(&bound, entries, side_effect::is_closure);
        let of = |functions: &[FunctionId]| -> Vec<_> {
            (0..).map(ContextId).zip(bound.routines()).filter(|(_, own)| functions.contains(&own.key.function)).map(|(context, _)| context).collect()
        };
        let all: Vec<_> = std::iter::once(entries.main).chain(entries.handlers.iter().copied()).collect();
        let replayed: Vec<_> = all.iter().filter(|entry| !entries.queries.contains(entry)).copied().collect();
        let replayed = Ways::new(&bound, &replayed, |own, call| side_effect::is_closure(own, call) || is_query(own, call));
        let in_handlers = ways(&entries.handlers);
        let ways = ways(&all);
        let only_in_queries = ways.contexts().filter(|context| replayed.to(*context).is_none()).collect();
        let ways = ways.with_lost(&bound, side_effect::is_closure);
        let changing: Vec<_> = all.iter().filter(|entry| !entries.queries.contains(entry) && !entries.validators.contains(entry)).copied().collect();
        let changing: BTreeSet<_> = Ways::new(&bound, &changing, |own, call| side_effect::is_closure(own, call) || is_query(own, call)).contexts().collect();
        let messages = |functions: &[FunctionId], role| {
            let own = of(functions).into_iter().map(|context| (context, None));

            Zone::new(&bound, own.chain(answers.registered.starts(&bound, role)).collect(), changing.clone())
        };

        let mut facts = Self {
            bind,
            only_in_queries,
            side_effects: Zone::new(&bound, side_effect::closures(&bound, &ways), ways.contexts().collect()),
            queries: messages(&entries.queries, Role::Handler(MessageKind::Query)),
            validators: messages(&entries.validators, Role::Validator),
            ways,
            others: Others::new(&touches, in_handlers.contexts()),
            in_handlers,
            main: of(&[entries.main]),
            handlers: of(&entries.handlers),
            changed: touched(&bound).into_iter().filter(|touched| touched.is_changed).map(|touched| touched.name).collect(),
            bound,
            touches,
            workflow,
            answers,
            started: entries.started,
            replay: OnceCell::new(),
            left_first_run: OnceCell::new(),
            left_packages: OnceCell::new(),
            kept: Kept::default(),
        };
        facts.kept = Kept::of(&facts);

        facts
    }

    pub fn entries(&self) -> Vec<ContextId> {
        self.main.iter().chain(&self.handlers).copied().collect()
    }
}
