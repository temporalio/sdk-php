use super::registered::{Registered, is_query};
use super::side_effect;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, FunctionId, Nothing, Step};
use twa_ir::questions::{Exits, Others, Reads, Touches, Ways};
use twa_ir::values::{Bound, Engine, Language, Observer, Spot, View};

pub struct Asked {
    pub bound: Bound,
    pub ways: Ways,
    pub main: Vec<ContextId>,
    pub handlers: Vec<ContextId>,
    pub in_handlers: Ways,
    pub only_in_queries: BTreeSet<ContextId>,
    pub others: Others,
    pub reads: Reads,
    pub exits: Exits,
    pub touches: Touches,
    pub registered: Registered,
}

#[derive(Default)]
struct Answers {
    reads: Reads,
    exits: Exits,
    touches: Touches,
    registered: Registered,
}

impl Asked {
    pub fn new<L: Language>(engine: &mut Engine<'_, L>, main: FunctionId, handlers: &[FunctionId], queries: &[FunctionId]) -> Self {
        let Answers { reads, exits, mut touches, registered } = engine.ask(Answers::default());
        touches.follow(engine.links());
        let bound = engine.bound();
        let entries: Vec<_> = std::iter::once(main).chain(handlers.iter().copied()).collect();
        let ways = |entries: &[FunctionId]| Ways::new(&bound, entries, side_effect::is_closure);
        let of = |functions: &[FunctionId]| {
            (0..).map(ContextId).zip(bound.routines()).filter(|(_, own)| functions.contains(&own.key.function)).map(|(context, _)| context).collect()
        };
        let in_handlers = ways(handlers);
        let others = Others::new(&touches, in_handlers.contexts());

        let ways = ways(&entries);
        let replayed: Vec<_> = entries.iter().filter(|entry| !queries.contains(entry)).copied().collect();
        let replayed = Ways::new(&bound, &replayed, |own, call| side_effect::is_closure(own, call) || is_query(own, call));
        let only_in_queries = ways.contexts().filter(|context| replayed.to(*context).is_none()).collect();
        let ways = ways.with_lost(&bound, side_effect::is_closure);

        Self { ways, main: of(&[main]), handlers: of(handlers), in_handlers, only_in_queries, others, bound, reads, exits, touches, registered }
    }

    pub fn entries(&self) -> Vec<ContextId> {
        self.main.iter().chain(&self.handlers).copied().collect()
    }
}

impl Observer for Answers {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        self.reads.step(spot, step, view);
        self.touches.step(spot, step, view);
        self.registered.step(spot, step, view);
    }

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        self.exits.end(spot, end, view);
        self.touches.end(spot, end, view);
    }
}
