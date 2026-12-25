use super::bound::{Bound, BoundRoutine, CallSite};
use super::held::Held;
use super::summary::{Summary, keep_common};
use crate::engine::ContextId;
use crate::graph::{Base, BlockId, Constant, Creation, End, Instruction, Key, Link, Meaning, Name, Nothing, Operand, Place, Register, Site, Slot, Step};
use crate::hash::Map;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Unseen = Map<Site, BTreeSet<Key>>;

struct Walk<'a> {
    routine: &'a BoundRoutine,
    slot: Option<Slot>,
    entries: BTreeMap<BlockId, Held>,
    queue: BTreeSet<BlockId>,
    summary: Summary,
}

struct Objects<'a> {
    bound: &'a Bound,
    summaries: Map<ContextId, Summary>,
}

pub(super) fn unseen(bound: &Bound, given: &BTreeSet<Site>) -> Unseen {
    let mut objects = Objects { bound, summaries: Map::default() };
    let mut unseen = Unseen::default();
    for routine in bound.routines() {
        for (place, into, fields) in objects_of(routine) {
            let site = routine.sites[place.block][place.step];
            let mut summary = objects.after(routine, place, into);
            if given.contains(&site) {
                summary.escaped.get_or_insert_default();
            }
            let names = fields.iter().map(|(name, _)| Key::text(name)).chain(summary.escaped.iter().flatten().cloned());
            let own: BTreeSet<_> = names.filter(|key| summary.is_unseen(key)).collect();
            unseen.entry(site).and_modify(|keys| keys.retain(|key| own.contains(key))).or_insert(own);
        }
    }
    unseen.retain(|_, keys| !keys.is_empty());

    unseen
}

fn objects_of(routine: &BoundRoutine) -> impl Iterator<Item = (CallSite, Register, &[(Name, Operand)])> {
    let places = routine.sites.iter().enumerate().flat_map(|(block, sites)| (0..sites.len()).map(move |step| CallSite { block, step }));

    places.filter_map(|place| {
        let step = &routine.routine.blocks[place.block].steps[place.step];
        match (&step.instruction, step.into) {
            (Instruction::New(Creation::Object { fields, .. }), Some(into)) => Some((place, into, fields.as_slice())),
            _ => None,
        }
    })
}

fn base(place: &Place<Nothing>) -> Option<Operand> {
    match &place.base {
        Base::Slot(slot) => Some(Operand::Slot(*slot)),
        Base::Value(value) => Some(value.clone()),
        Base::Global(_) => None,
        Base::Late(late) => match *late {},
    }
}

fn first_field(place: &Place<Nothing>) -> Option<Key> {
    match place.links.first() {
        Some(Link::Field(Operand::Constant(Constant::Text(name)))) => Some(Key::Text(name.clone())),
        _ => None,
    }
}

impl Objects<'_> {
    fn after(&mut self, routine: &BoundRoutine, place: CallSite, register: Register) -> Summary {
        let mut walk = Walk::new(routine, None);
        self.block(&mut walk, place.block, place.step + 1, Held::object(register));
        while let Some(block) = walk.queue.pop_first() {
            let held = walk.entries[&block].clone();
            self.block(&mut walk, block, 0, held);
        }

        walk.summary
    }

    fn receiver(&mut self, context: ContextId) -> Summary {
        if let Some(summary) = self.summaries.get(&context) {
            return summary.clone();
        }
        self.summaries.insert(context, Summary::hidden());
        let routine = self.bound.routine(context);
        if routine.routine.is_coroutine || routine.routine.receiver.is_none() {
            return Summary::hidden();
        }
        let mut walk = Walk::new(routine, routine.routine.receiver);
        walk.arrive(0, &Held::default());
        while let Some(block) = walk.queue.pop_first() {
            let held = walk.entries[&block].clone();
            self.block(&mut walk, block, 0, held);
        }
        self.summaries.insert(context, walk.summary.clone());

        walk.summary
    }

    fn block(&mut self, walk: &mut Walk<'_>, id: BlockId, first: usize, mut held: Held) {
        let block = &walk.routine.routine.blocks[id];
        for (index, step) in block.steps.iter().enumerate().skip(first) {
            let place = CallSite { block: id, step: index };
            walk.caught(place, block.handler, &held);
            let routine = walk.routine;
            routine.asked.get(&place).into_iter().flatten().for_each(|key| walk.summary.read(key, &held));
            self.step(walk, place, step, &mut held);
            if walk.is_lost(&held) {
                return;
            }
        }
        walk.caught(CallSite { block: id, step: block.steps.len() }, block.handler, &held);
        if block.end.operands().into_iter().any(|operand| walk.can_be(&held, operand)) {
            walk.escape(&mut held);
        }
        if let End::Return(_) = block.end {
            keep_common(&mut walk.summary.written, &held.written);
        }
        if walk.is_lost(&held) {
            return;
        }
        if let Some(next) = block.abandon.filter(|_| matches!(block.end, End::Suspend { .. })) {
            walk.arrive(next, &held);
        }
        block.end.written().into_iter().for_each(|register| held.forget(register));
        for next in block.end.successors() {
            walk.arrive(next, &held);
        }
    }

    fn step(&mut self, walk: &mut Walk<'_>, place: CallSite, step: &Step<Nothing>, held: &mut Held) {
        let is_object = |operand: &Operand| walk.is_object(held, operand);
        let (mut new_object, mut new_method) = (false, false);
        match &step.instruction {
            Instruction::Load(place, row) if place.links.is_empty() && row.meaning.is_copy() && walk.is_whole(held, place) => new_object = true,
            Instruction::Compute(row, operands) if row.meaning == Meaning::Copy && operands.iter().all(is_object) => new_object = true,
            Instruction::New(Creation::Method { owner, .. }) if is_object(owner) => new_method = true,
            Instruction::Call(Operand::Register(method), arguments)
                if held.methods.contains(method) && !arguments.iter().any(|argument| walk.can_be(held, argument.operand())) =>
            {
                self.call(walk, place, held);
            }
            instruction => walk.visit(instruction, held),
        }
        if let Some(into) = step.into {
            held.forget(into);
            if new_object {
                held.add_object(into);
            }
            if new_method {
                held.add_method(into);
            }
        }
    }

    fn call(&mut self, walk: &mut Walk<'_>, place: CallSite, held: &mut Held) {
        let Some(contexts) = walk.routine.calls.get(&place) else { return walk.escape(held) };
        let mut written = None;
        let mut is_escaped = false;
        for context in contexts {
            let summary = self.receiver(*context);
            summary.read.iter().for_each(|key| walk.summary.read(key, held));
            if let Some(escaped) = summary.escaped {
                is_escaped = true;
                walk.summary.escape(&held.written.union(&escaped).cloned().collect());
            }
            if let Some(own) = &summary.written {
                keep_common(&mut written, own);
            }
        }
        held.written.extend(written.into_iter().flatten());
        if is_escaped && walk.slot.is_none() {
            held.lose();
        }
    }
}

impl<'a> Walk<'a> {
    fn new(routine: &'a BoundRoutine, slot: Option<Slot>) -> Self {
        Self { routine, slot, entries: BTreeMap::new(), queue: BTreeSet::new(), summary: Summary::default() }
    }

    fn is_lost(&self, held: &Held) -> bool {
        self.slot.is_none() && held.possible.is_empty()
    }

    fn escape(&mut self, held: &mut Held) {
        self.summary.escape(&held.written);
        if self.slot.is_none() {
            held.lose();
        }
    }

    fn is_object(&self, held: &Held, operand: &Operand) -> bool {
        match operand {
            Operand::Register(register) => held.objects.contains(register),
            Operand::Slot(slot) => self.slot == Some(*slot),
            Operand::Constant(_) | Operand::Function(_) => false,
        }
    }

    fn can_be(&self, held: &Held, operand: &Operand) -> bool {
        matches!(operand, Operand::Register(register) if held.possible.contains(register)) || self.is_object(held, operand)
    }

    fn is_whole(&self, held: &Held, place: &Place<Nothing>) -> bool {
        base(place).is_some_and(|operand| self.is_object(held, &operand))
    }

    fn caught(&mut self, place: CallSite, handler: Option<BlockId>, held: &Held) {
        if let Some(handler) = handler.filter(|_| self.routine.raises.contains(&place)) {
            self.arrive(handler, held);
        }
    }

    fn arrive(&mut self, block: BlockId, held: &Held) {
        let mut held = held.clone();
        self.routine.routine.blocks[block].error.into_iter().for_each(|error| held.forget(error));
        let has_changed = match self.entries.get_mut(&block) {
            Some(own) => own.join(&held),
            None => {
                self.entries.insert(block, held);

                true
            }
        };
        if has_changed {
            self.queue.insert(block);
        }
    }

    fn visit(&mut self, instruction: &Instruction<Nothing>, held: &mut Held) {
        let mut operands = instruction.operands();
        if let [place] = instruction.places()[..]
            && self.is_whole(held, place)
            && let Some(key) = first_field(place)
        {
            if let Base::Value(_) = place.base {
                operands.remove(0);
            }
            if !operands.into_iter().any(|operand| self.can_be(held, operand)) {
                match instruction {
                    Instruction::Store(..) if place.links.len() == 1 => drop(held.written.insert(key)),
                    _ => self.summary.read(&key, held),
                }

                return;
            }
        }
        let has_place = instruction.places().into_iter().filter_map(base).any(|operand| self.can_be(held, &operand));
        let sees_frame = self.slot.is_some() && matches!(instruction, Instruction::Unknown { .. });
        if has_place || sees_frame || instruction.operands().into_iter().any(|operand| self.can_be(held, operand)) {
            self.escape(held);
        }
    }
}
