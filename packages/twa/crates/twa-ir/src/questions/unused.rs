use crate::graph::{Base, Instruction, Link, Meaning, Nothing, Operand, Passing, Reach, Register, Routine, Slot};
use std::collections::BTreeSet;

pub fn is_unused(routine: &Routine<Nothing>, register: Register) -> bool {
    let references = references(routine);
    let (mut registers, mut slots) = (BTreeSet::from([register]), BTreeSet::<Slot>::new());
    loop {
        let before = (registers.len(), slots.len());
        for block in &routine.blocks {
            for step in &block.steps {
                let is_held = |operand: &Operand| match operand {
                    Operand::Register(register) => registers.contains(register),
                    Operand::Slot(slot) => slots.contains(slot),
                    Operand::Constant(_) | Operand::Function(_) => false,
                };
                let is_read = !matches!(step.instruction, Instruction::Store(..) | Instruction::Unset(_))
                    && step.instruction.places().into_iter().any(|place| matches!(place.base, Base::Slot(slot) if slots.contains(&slot)));
                if is_read || matches!(step.instruction, Instruction::Unknown { reach: Reach::Frame, .. }) && !slots.is_empty() {
                    return false;
                }
                if !step.instruction.operands().into_iter().any(is_held) {
                    continue;
                }
                match &step.instruction {
                    Instruction::Store(place, Operand::Register(_)) if place.links.iter().all(|link| !matches!(link, Link::Field(_))) => {
                        let Base::Slot(slot) = place.base else { return false };
                        if references.contains(&slot) {
                            return false;
                        }
                        slots.insert(slot);
                        registers.extend(step.into);
                    }
                    Instruction::Compute(row, _) if matches!(row.meaning, Meaning::Copy | Meaning::List | Meaning::Map) => registers.extend(step.into),
                    _ => return false,
                }
            }
            let is_held = |operand: &&Operand| match operand {
                Operand::Register(register) => registers.contains(register),
                Operand::Slot(slot) => slots.contains(slot),
                Operand::Constant(_) | Operand::Function(_) => false,
            };
            if block.end.operands().iter().any(is_held) {
                return false;
            }
        }
        if before == (registers.len(), slots.len()) {
            return true;
        }
    }
}

fn references(routine: &Routine<Nothing>) -> BTreeSet<Slot> {
    let shared = routine.captures.iter().chain(&routine.parameters).filter(|parameter| parameter.passing == Passing::Cell).map(|parameter| parameter.slot);
    let steps = routine.blocks.iter().flat_map(|block| &block.steps);
    let referred = steps.filter_map(|step| match &step.instruction {
        Instruction::Refer(place) | Instruction::Bind(place, _) => Some(place),
        _ => None,
    });

    shared.chain(referred.filter_map(|place| if let Base::Slot(slot) = place.base { Some(slot) } else { None })).collect()
}
