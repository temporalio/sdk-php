use crate::late::{Base, Instruction, Place, Routine};
use std::collections::BTreeSet;
use std::rc::Rc;
use twa_ir::graph::{Constant, Link, Operand, Slot};

pub(super) type Names = BTreeSet<Rc<[u8]>>;

pub(super) fn before(routine: &Routine, this: Option<Slot>) -> Vec<Names> {
    let mut entries = vec![Names::new(); routine.blocks.len()];
    let mut pending: Vec<_> = (0..routine.blocks.len()).rev().collect();
    while let Some(id) = pending.pop() {
        let block = &routine.blocks[id];
        let mut names = entries[id].clone();
        block.steps.iter().for_each(|step| run(&mut names, &step.instruction, this));
        for next in block.successors() {
            let count = entries[next].len();
            entries[next].extend(names.iter().cloned());
            if entries[next].len() > count {
                pending.push(next);
            }
        }
    }

    entries
}

pub(super) fn run(names: &mut Names, instruction: &Instruction, this: Option<Slot>) {
    if let Instruction::Store(place, _) | Instruction::Refer(place) | Instruction::Bind(place, _) = instruction {
        names.extend(own_field(place, this).cloned());
    }
}

pub(super) fn own_field(place: &Place, this: Option<Slot>) -> Option<&Rc<[u8]>> {
    match (&place.base, &place.links[..]) {
        (Base::Slot(slot), [Link::Field(Operand::Constant(Constant::Text(name))), ..]) if Some(*slot) == this => Some(name),
        _ => None,
    }
}
