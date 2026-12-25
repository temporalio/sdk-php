use super::context::Contexts;
use super::heap::{Heap, Object};
use super::language::Language;
use super::limits::{Limits, without_body};
use super::observer::Observer;
use super::place::has_globals;
use super::record::Record;
use super::state::State;
use super::unseen::Unseen;
use super::writes::Writes;
use crate::engine::{ContextId, Flow, Work};
use crate::graph::{Constant, FunctionId, Key, Site};
use crate::hash::Map;
use crate::value::{Atom, Content, Kinds, Links, Names, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Fact {
    Returned(ContextId),
    Raised(ContextId),
    Written(ContextId),
    Exposed(ContextId),
    Object(Site),
    Coroutine(Site),
    Reached(Site),
    Outside,
}

pub(super) struct Values<'a, L: Language> {
    pub(super) language: &'a L,
    pub(super) names: Names,
    pub(super) links: Links,
    pub(super) heap: Heap,
    pub(super) contexts: Contexts,
    pub(super) flows: Map<FunctionId, Rc<Flow<L::Late>>>,
    pub(super) outside: Writes,
    pub(super) lost: Vec<Atom>,
    pub(super) released: BTreeSet<Atom>,
    pub(super) current: ContextId,
    pub(super) is_apart: bool,
    pub(super) started_by_lost: BTreeMap<ContextId, BTreeSet<ContextId>>,
    pub(super) entered: Map<(FunctionId, Atom, Option<FunctionId>), Vec<ContextId>>,
    pub(super) unseen: Unseen,
    pub(super) limits: Limits,
    pub(super) record: Record,
    pub(super) observer: Option<Rc<RefCell<dyn Observer + 'a>>>,
}

impl<'a, L: Language> Values<'a, L> {
    pub(super) fn new(language: &'a L, unseen: Unseen, limits: Limits) -> Self {
        Self {
            language,
            names: Names::default(),
            links: Links::default(),
            heap: Heap::new(limits.is_wide, !limits.left_out.is_empty()),
            contexts: Contexts::default(),
            flows: Map::default(),
            outside: Writes::default(),
            lost: vec![],
            released: BTreeSet::new(),
            current: ContextId(0),
            is_apart: false,
            started_by_lost: BTreeMap::new(),
            entered: Map::default(),
            unseen,
            limits,
            record: Record::default(),
            observer: None,
        }
    }

    pub(super) fn flow_of(&mut self, function: FunctionId) -> Rc<Flow<L::Late>> {
        let (language, limits) = (self.language, &self.limits);
        let routine = || {
            let routine = language.routine(function);

            if limits.left_out.contains(&function) { without_body(&routine).into() } else { routine }
        };

        self.flows.entry(function).or_insert_with(|| Rc::new(Flow::new(function, routine()))).clone()
    }

    pub(super) fn outside_field(&self, object: &Object, key: Option<&Key>, wild: &Content) -> Content {
        let (Some(class), Some(key)) = (&object.class, key) else {
            let mut found = Content::any_or_absent();
            found.join(wild, &mut vec![]);

            return found;
        };
        let mut found = self.language.field(class, key);
        if object.filled.contains(key) {
            found = found.without(&Constant::Absent);
        }
        found.join(&self.language.admitted(class, key, wild), &mut vec![]);

        found
    }

    pub(super) fn is_outside(&self, pointer: &Content) -> bool {
        !pointer.classes().is_empty()
            || pointer.kinds().has(Kinds::OBJECT)
            || pointer.atoms().iter().filter_map(Atom::place).any(|site| self.heap.is_escaped(site))
    }

    pub(super) fn is_typed(&self, pointer: &Content, key: Option<&Key>) -> bool {
        let Some(key) = key else { return false };
        let has_classes_only = pointer.kinds().is_empty() && pointer.array().is_none();

        has_classes_only
            && pointer.classes().iter().all(|class| self.language.is_typed(class, key))
            && pointer.atoms().iter().all(|atom| matches!(atom, Atom::Object(_, class) if self.language.is_typed(class, key)))
    }

    pub(super) fn add_outside_writes(&mut self, writes: &Writes, work: &mut Work<Fact>) {
        let new = writes.places.iter().filter(|place| !self.outside.places.contains(place));
        new.for_each(|(site, _)| work.wake(&Fact::Reached(*site)));
        self.outside.join(writes);
    }

    pub(super) fn read_reach(&self, state: &State, work: &mut Work<Fact>) {
        let places = state.known.values().flat_map(|known| known.pointer.atoms()).filter_map(Atom::place);
        places.for_each(|site| work.read(Fact::Reached(site)));
    }

    pub(super) fn read_as_typed(&self, owner: &Content, key: Option<&Key>, value: Value) -> Value {
        let Some(key) = key.filter(|_| self.is_typed(owner, key)) else { return value };
        let own = owner.atoms().iter().filter_map(|atom| match atom {
            Atom::Object(_, class) => Some(class),
            _ => None,
        });
        let mut content = Content::default();
        for class in own.chain(owner.classes()) {
            content.join(&self.language.admitted(class, key, &value.content), &mut vec![]);
        }

        Value { content, ..value }
    }

    pub(super) fn kill(&self, state: &mut State, writes: &Writes) {
        if writes.suspends {
            return state.known.clear();
        }
        let is_hit = |writes: &Writes, pointer: &Content, key: &Key| pointer.atoms().iter().filter_map(Atom::place).any(|site| writes.has(site, key));
        state.known.retain(|(_, key), known| {
            let pointer = &known.pointer;

            !(is_hit(writes, pointer, key)
                || writes.reaches_outside && (self.is_outside(pointer) || has_globals(pointer) || is_hit(&self.outside, pointer, key)))
        });
    }
}
