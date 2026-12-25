use crate::late::{Base, Block, Instruction, Late, Routine};
use std::collections::BTreeSet;
use twa_ir::graph::{Passing, Slot};

pub(super) type Slots = BTreeSet<Slot>;

pub(super) fn before(routine: &Routine) -> Vec<Slots> {
    let given = routine.captures.iter().chain(&routine.parameters).filter(|parameter| parameter.passing == Passing::Value);
    let first: Slots = given.map(|parameter| parameter.slot).chain(routine.receiver).collect();
    let mut entries: Vec<Option<Slots>> = vec![None; routine.blocks.len()];
    entries[0] = Some(first);
    let mut pending = vec![0];
    while let Some(id) = pending.pop() {
        let block = &routine.blocks[id];
        let entry = entries[id].clone().expect("an entry of a block that has a way to it");
        let (all, kept) = after(block, entry);
        let next = block.end.successors().into_iter().map(|next| (next, &all));
        let raised = block.handler.into_iter().chain(block.abandon).map(|next| (next, &kept));
        for (next, slots) in next.chain(raised) {
            let new = entries[next].as_ref().map_or_else(|| slots.clone(), |old| old & slots);
            if entries[next].as_ref() != Some(&new) {
                entries[next] = Some(new);
                pending.push(next);
            }
        }
    }

    entries.into_iter().map(Option::unwrap_or_default).collect()
}

fn after(block: &Block, entry: Slots) -> (Slots, Slots) {
    let (mut all, mut kept) = (entry.clone(), entry);
    for step in &block.steps {
        run(&mut all, &step.instruction);
        kept = &kept & &all;
    }

    (all, kept)
}

pub(super) fn run(slots: &mut Slots, instruction: &Instruction) {
    match instruction {
        Instruction::Store(place, _) => {
            if let Base::Slot(slot) = place.base {
                slots.insert(slot);
            }
        }
        Instruction::Bind(place, _) | Instruction::Unset(place) if place.links.is_empty() => match place.base {
            Base::Slot(slot) => {
                slots.remove(&slot);
            }
            _ => slots.clear(),
        },
        Instruction::Late(Late::Evaluate(..)) => slots.clear(),
        _ => {}
    }
}
