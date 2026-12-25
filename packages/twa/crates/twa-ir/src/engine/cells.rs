use crate::graph::{Base, Instruction, LateForm, Passing, Place, Reach, Routine, Slot, Step};
use std::collections::BTreeSet;

pub(super) fn cells<Late: LateForm>(routine: &Routine<Late>) -> BTreeSet<Slot> {
    let given = routine.captures.iter().chain(&routine.parameters);
    let steps = || routine.blocks.iter().flat_map(|block| &block.steps);
    if steps().any(can_make_each_slot_a_cell) {
        return (0..routine.slots.len()).collect();
    }
    let made = steps().flat_map(|step| match &step.instruction {
        Instruction::Refer(place) | Instruction::Bind(place, _) => vec![place],
        Instruction::Unknown { reach: Reach::Places(_, places), .. } => places.iter().collect(),
        _ => vec![],
    });

    given.filter(|parameter| parameter.passing == Passing::Cell).map(|parameter| parameter.slot).chain(made.filter_map(whole_slot)).collect()
}

pub(super) fn whole_slot<Late: LateForm>(place: &Place<Late>) -> Option<Slot> {
    match place.base {
        Base::Slot(slot) if place.links.is_empty() => Some(slot),
        _ => None,
    }
}

fn can_make_each_slot_a_cell<Late: LateForm>(step: &Step<Late>) -> bool {
    match &step.instruction {
        Instruction::Late(_) | Instruction::Unknown { reach: Reach::Frame, .. } => true,
        instruction => instruction.places().iter().any(|place| matches!(place.base, Base::Late(_))),
    }
}
