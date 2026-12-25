use super::bound::Bound;
use super::inputs::Inputs;
use super::language::Language;
use super::limits::{Limits, VISITS};
use super::observer::Observer;
use super::record::Record;
use super::table::Values;
use super::unseen::{Unseen, unseen};
use crate::engine::{Solver, Work};
use crate::graph::{FunctionId, Key, Site};
use crate::value::{Atom, Content, Links, Source, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Entry {
    pub function: FunctionId,
    pub receiver: Option<Content>,
    pub arguments: Vec<Content>,
    pub is_apart: bool,
}

impl Entry {
    fn objects(&self) -> impl Iterator<Item = Site> {
        self.receiver.iter().chain(&self.arguments).flat_map(Content::atoms).filter_map(Atom::place)
    }
}

pub struct Engine<'a, L: Language> {
    solver: Solver<Values<'a, L>>,
}

impl<'a, L: Language> Engine<'a, L> {
    pub fn new(language: &'a L, entries: &[Entry]) -> Self {
        Self::within(VISITS, language, entries)
    }

    pub fn within(visits: u64, language: &'a L, entries: &[Entry]) -> Self {
        let mut limits = Limits::default();
        let first = Self::with(visits, &mut limits, language, entries, &Unseen::default());
        let mut unseen = unseen(&first.bound(), &entries.iter().flat_map(Entry::objects).collect());
        first.keep_useful(&mut unseen);

        if unseen.is_empty() { first } else { Self::with(visits, &mut limits, language, entries, &unseen) }
    }

    fn with(visits: u64, limits: &mut Limits, language: &'a L, entries: &[Entry], unseen: &Unseen) -> Self {
        let functions: BTreeSet<_> = entries.iter().map(|entry| entry.function).collect();
        loop {
            let mut solver = Self::start(Values::new(language, unseen.clone(), limits.clone()), entries);
            if solver.run(limits.visits(visits)) {
                solver.domain.record = Record::default();
                solver.repeat();

                return Self { solver };
            }
            let mut work = BTreeMap::new();
            for (context, count) in solver.visits() {
                *work.entry(solver.domain.contexts.key(context).function).or_default() += count;
            }
            limits.tighten(&work, &functions);
        }
    }

    fn start(mut values: Values<'a, L>, entries: &[Entry]) -> Solver<Values<'a, L>> {
        let mut work = Work::default();
        for entry in entries {
            let flow = values.flow_of(entry.function);
            let argument = |(index, content): (u32, &Content)| Value::unknown(content.clone(), Source::Argument(entry.function, index));
            let inputs =
                Inputs { receiver: entry.receiver.clone().map(Value::new), captures: vec![], arguments: (0..).zip(&entry.arguments).map(argument).collect() };
            for context in values.enter(&flow, inputs, entry.is_apart.then_some(entry.function), &mut work) {
                values.mark_outside(context, &mut work);
            }
        }

        Solver::new(values, work)
    }

    fn keep_useful(&self, unseen: &mut Unseen) {
        let objects = &self.solver.domain.heap.objects;
        let is_useful = |site: &Site, key: &Key| {
            let content = objects.get(site).and_then(|object| object.fields.get(key)).map(|value| &value.content);

            content.is_some_and(|content| content.single().is_none() && !content.atoms().iter().any(|atom| matches!(atom, Atom::Cell(_))))
        };
        unseen.retain(|site, keys| {
            keys.retain(|key| is_useful(site, key));

            !keys.is_empty()
        });
    }

    pub fn is_stable(&self) -> bool {
        self.solver.is_done()
    }

    pub fn ask<O: Observer + 'a>(&mut self, question: O) -> O {
        let question = Rc::new(RefCell::new(question));
        self.solver.domain.observer = Some(question.clone());
        self.solver.repeat();
        self.solver.domain.observer = None;

        Rc::into_inner(question).expect("the engine gives the question back").into_inner()
    }

    pub fn left_out(&self) -> &BTreeSet<FunctionId> {
        &self.solver.domain.limits.left_out
    }

    pub(super) fn values(&self) -> &Values<'a, L> {
        &self.solver.domain
    }

    pub fn links(&self) -> &Links {
        &self.solver.domain.links
    }

    pub fn raised(&self, function: FunctionId) -> Option<Value> {
        let contexts = self.solver.domain.contexts.all.iter().filter(|context| context.key.function == function);

        contexts.filter_map(|context| context.raised.clone()).reduce(|mut all, raised| {
            all.join(&raised, &mut vec![]);

            all
        })
    }

    pub fn bound(&self) -> Bound {
        Bound::new(&self.solver.domain, &self.solver.reached())
    }
}
