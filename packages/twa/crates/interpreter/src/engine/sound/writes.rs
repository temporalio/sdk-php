use super::cover::cells;
use super::effects::Fields;
use super::print::{Print, fields};
use super::real::DEPTH;
use super::watch::title;
use crate::engine::Engine;
use crate::engine::bound::graph::Graph;
use crate::engine::frame::Frame;
use crate::engine::object::Instance;
use std::collections::BTreeSet;
use std::rc::{Rc, Weak};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Base, Instruction, Key, Site};

const COPIES: usize = 400;
const OBJECTS: usize = 40;

struct Lent {
    slot: usize,
    address: usize,
    value: Print,
    sites: BTreeSet<Site>,
}

pub struct Before {
    objects: Vec<(Weak<Instance>, Site, Fields)>,
    slots: Vec<Lent>,
    contexts: BTreeSet<ContextId>,
}

impl Before {
    fn has_write(&self, graph: &Graph, site: Site, key: &Key) -> bool {
        let facts = &graph.facts;
        let is_place = |(own, field): &(Site, Option<Key>)| *own == site && field.as_ref().is_none_or(|field| field == key);

        self.contexts.iter().any(|context| {
            let exits = &facts.exits[context.0 as usize];
            let is_outside = exits.reaches_outside && (facts.escaped.contains(&site) || facts.outside.iter().any(is_place));

            is_outside || exits.places.iter().any(is_place)
        })
    }

    fn has_cell_write(&self, graph: &Graph) -> bool {
        let is_cell = |(_, key): &(Site, Option<Key>)| key.as_ref().is_none_or(|key| *key == Key::Content);

        self.contexts.iter().map(|context| &graph.facts.exits[context.0 as usize]).any(|exits| exits.reaches_outside || exits.places.iter().any(is_cell))
    }
}

impl Engine<'_> {
    pub fn before_call(&mut self, frame: &Frame) -> Option<Before> {
        if !self.is_watched() || self.bound.entering.is_empty() || self.bound.watch.copies > COPIES {
            return None;
        }
        self.bound.watch.copies += 1;
        let copy = |(object, site): (Rc<Instance>, Site)| (Rc::downgrade(&object), site, fields(&object));
        let objects = self.bound.watch.births.alive().take(OBJECTS).map(copy).collect();

        Some(Before { objects, slots: self.slots_of(frame), contexts: self.bound.entering.clone() })
    }

    fn slots_of(&self, frame: &Frame) -> Vec<Lent> {
        let lent = |slot: usize| {
            let cell = frame.find(slot)?;
            let value = Print::of_cell(&cell, DEPTH);

            Some(Lent { slot, address: Rc::as_ptr(&cell) as usize, value, sites: self.sites_of(frame, slot)? })
        };

        (0..frame.routine.slots.len()).filter_map(lent).collect()
    }

    fn sites_of(&self, frame: &Frame, slot: usize) -> Option<BTreeSet<Site>> {
        let (bond, graph) = (frame.bond.as_ref()?, self.bound.graph.as_ref()?);
        let mut sites = BTreeSet::new();
        for context in bond.alive.borrow().iter() {
            let place = (*context, frame.block, frame.step);
            sites.extend(cells(&graph.facts.seen.get(&place)?.state.slots()[slot].content));
            for (part, step) in graph.facts.steps.get(&place)?.iter().enumerate() {
                if matches!(&step.instruction, Instruction::Refer(from) if from.links.is_empty() && matches!(from.base, Base::Slot(own) if own == slot)) {
                    sites.insert(Site { function: bond.function, block: frame.block as u32, step: frame.step as u32, part: part as u32 });
                }
            }
        }

        Some(sites)
    }

    pub fn after_call(&mut self, frame: &Frame, before: &Before) {
        let Some(graph) = self.bound.graph.clone().filter(|_| self.is_watched()) else { return };
        let detail = self.lost_field(&graph, before).or_else(|| lost_slot(&graph, frame, before));
        if let Some(detail) = detail {
            let line = frame.activation.line.get();
            self.violate("the writes of a call", line, title(frame, frame.step), format!("the call changes {detail}, and the engine does not know it"));
        }
    }

    fn lost_field(&self, graph: &Graph, before: &Before) -> Option<String> {
        for (object, site, old) in &before.objects {
            let Some(object) = object.upgrade() else { continue };
            for (key, value) in fields(&object).iter().filter(|(_, value)| value.is_known()) {
                let known = old.iter().find(|(own, _)| own == key).map(|(_, value)| value);
                if known.is_some_and(|known| known == value || !known.is_known()) {
                    continue;
                }
                let key = Key::Text(key.bytes());
                let is_cell_only = known.is_some_and(|known| known.has_same_places(value));
                if !before.has_write(graph, *site, &key) && !(is_cell_only && before.has_cell_write(graph)) {
                    return Some(format!("{key:?} of {object:?}"));
                }
            }
        }

        None
    }
}

fn lost_slot(graph: &Graph, frame: &Frame, before: &Before) -> Option<String> {
    let is_lost = |lent: &&Lent| {
        let Some(cell) = frame.find(lent.slot).filter(|cell| Rc::as_ptr(cell) as usize == lent.address) else { return false };
        let value = Print::of_cell(&cell, DEPTH);
        let is_same = value == lent.value || !value.is_known() || !lent.value.is_known();
        let is_cell_only = lent.value.has_same_places(&value) && before.has_cell_write(graph);

        !is_same && !is_cell_only && !lent.sites.iter().any(|site| before.has_write(graph, *site, &Key::Content))
    };

    before.slots.iter().find(is_lost).map(|lent| format!("the variable ${}", frame.routine.slots[lent.slot]))
}
