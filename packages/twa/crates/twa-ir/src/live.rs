use crate::graph::{Block, LateForm, Operand, Register};
use std::collections::BTreeSet;

type Set = BTreeSet<Register>;

#[derive(Clone, Debug, Default)]
pub struct Dead {
    pub at_entry: Vec<Register>,
    pub after_step: Vec<Vec<Register>>,
}

pub fn dead<Late: LateForm>(blocks: &[Block<Late>]) -> Vec<Dead> {
    let before = entries(blocks);
    let mut arriving = vec![Set::new(); blocks.len()];
    let mut result = vec![];
    for block in blocks {
        let caught = caught(block, &before);
        let mut live = exit(block, &before);
        let leaving: Set = live.iter().copied().chain(registers(block.end.operands())).chain(block.end.written()).collect();
        for next in block.successors() {
            arriving[next].extend(&leaving);
        }
        write(&mut live, block.end.written(), &caught);
        live.extend(registers(block.end.operands()));
        let mut after_step = vec![];
        for step in block.steps.iter().rev() {
            let used: Set = registers(step.instruction.operands()).into_iter().chain(step.into).collect();
            after_step.push(used.difference(&live).copied().collect());
            write(&mut live, step.into, &caught);
            live.extend(registers(step.instruction.operands()));
        }
        after_step.reverse();
        for next in block.handler.iter().chain(&block.abandon) {
            arriving[*next].extend(block.steps.iter().filter_map(|step| step.into));
            arriving[*next].extend(&live);
        }
        result.push(Dead { at_entry: vec![], after_step });
    }
    for (((dead, block), arriving), before) in result.iter_mut().zip(blocks).zip(arriving).zip(&before) {
        dead.at_entry = arriving.difference(before).copied().filter(|register| Some(*register) != block.error).collect();
    }

    result
}

fn write(live: &mut Set, into: Option<Register>, caught: &Set) {
    if let Some(into) = into.filter(|into| !caught.contains(into)) {
        live.remove(&into);
    }
}

fn registers(operands: Vec<&Operand>) -> Set {
    let register = |operand: &Operand| match operand {
        Operand::Register(register) => Some(*register),
        Operand::Slot(_) | Operand::Constant(_) | Operand::Function(_) => None,
    };

    operands.into_iter().filter_map(register).collect()
}

fn entries<Late: LateForm>(blocks: &[Block<Late>]) -> Vec<Set> {
    let mut before = vec![Set::new(); blocks.len()];
    let mut has_changed = true;
    while has_changed {
        has_changed = false;
        for id in (0..blocks.len()).rev() {
            let live = entry(&blocks[id], &before);
            if live != before[id] {
                before[id] = live;
                has_changed = true;
            }
        }
    }

    before
}

fn caught<Late: LateForm>(block: &Block<Late>, before: &[Set]) -> Set {
    block.handler.iter().chain(&block.abandon).flat_map(|next| before[*next].iter().copied()).collect()
}

fn exit<Late: LateForm>(block: &Block<Late>, before: &[Set]) -> Set {
    block.successors().flat_map(|next| before[next].iter().copied()).collect()
}

fn entry<Late: LateForm>(block: &Block<Late>, before: &[Set]) -> Set {
    let caught = caught(block, before);
    let mut live = exit(block, before);
    write(&mut live, block.end.written(), &caught);
    live.extend(registers(block.end.operands()));
    for step in block.steps.iter().rev() {
        write(&mut live, step.into, &caught);
        live.extend(registers(step.instruction.operands()));
    }
    if let Some(error) = block.error {
        live.remove(&error);
    }

    live
}
