use super::guess::enter;
use super::loops::Loops;
use super::own;
use super::writes::Written;
use crate::table::Table;
use std::collections::BTreeSet;
use twa_ir::engine::Live;
use twa_ir::graph::{Block, BlockId, Constant, End, Instruction, Link, Meaning, Nothing, Operand, Place, Register, Routine, Slot, Step};

const SUM: &str = "+";

struct Counted {
    limit: Operand,
    after: BlockId,
    slots: BTreeSet<Slot>,
    registers: BTreeSet<Register>,
}

pub(super) fn skip(routine: &mut Routine<Nothing>, table: &dyn Table) {
    let loops = Loops::new(routine);
    let cells = Live::new(routine, &[]);
    let counted: Vec<_> = loops.iter().filter_map(|(head, members)| Some((head, members, counted(routine, table, &cells, head, members)?))).collect();
    for (head, members, own) in counted {
        let line = routine.blocks[head].line;
        let (test, unknown) = (routine.blocks.len(), routine.registers);
        routine.registers += 2;
        for (id, block) in routine.blocks.iter_mut().enumerate() {
            if !members.contains(&id) {
                enter(&mut block.end, head, test);
            }
        }
        let step = |into, instruction| Step { into, instruction, line };
        let handler = routine.blocks[head].handler;
        let block = |steps, end| Block { steps, end, line, handler, error: None, abandon: None };
        let is_unknown = step(Some(unknown), own::compute(own::UNKNOWN, vec![own.limit]));
        routine.blocks.push(block(vec![is_unknown], End::Branch { condition: Operand::Register(unknown), then: test + 1, otherwise: head }));
        let value = || own::compute(&own::given("Opaque"), vec![]);
        let mut steps = vec![step(Some(unknown + 1), value())];
        steps.extend(own.slots.into_iter().map(|slot| step(None, Instruction::Store(Place::slot(slot), Operand::Register(unknown + 1)))));
        steps.extend(own.registers.into_iter().map(|register| step(Some(register), value())));
        routine.blocks.push(block(steps, End::Jump(own.after)));
    }
}

fn counted(routine: &Routine<Nothing>, table: &dyn Table, cells: &Live, head: BlockId, members: &BTreeSet<BlockId>) -> Option<Counted> {
    let End::Branch { condition: Operand::Register(condition), then, otherwise } = &routine.blocks[head].end else { return None };
    let after = *otherwise;
    if !members.contains(then) || members.contains(&after) {
        return None;
    }
    let test = routine.blocks[head].steps.iter().rfind(|step| step.into == Some(*condition))?;
    let Instruction::Compute(row, operands) = &test.instruction else { return None };
    let [Operand::Slot(counter), limit] = &operands[..] else { return None };
    if !matches!(row.meaning, Meaning::Less | Meaning::LessOrEqual) {
        return None;
    }
    let mut own = Counted { limit: limit.clone(), after, slots: BTreeSet::new(), registers: BTreeSet::new() };
    let mut raises_the_counter = BTreeSet::new();
    for id in members {
        let block = &routine.blocks[*id];
        if *id != head && block.end.successors().iter().any(|next| !members.contains(next)) || !matches!(block.end, End::Jump(_) | End::Branch { .. }) {
            return None;
        }
        for (position, step) in block.steps.iter().enumerate() {
            match local(step, table)? {
                Some(slot) if slot == *counter => {
                    raises_the_counter.extend([is_raised(&block.steps[..position], step, slot).then_some(*id)?]);
                }
                Some(slot) if cells.is_cell(slot) => return None,
                Some(slot) => own.slots.extend([slot]),
                None => {}
            }
            own.registers.extend(step.into);
        }
    }
    let is_fixed = match limit {
        Operand::Slot(slot) => !own.slots.contains(slot) && slot != counter && !cells.is_cell(*slot),
        Operand::Register(register) => !own.registers.contains(register),
        _ => true,
    };
    own.slots.insert(*counter);

    (is_fixed && !cells.is_cell(*counter) && !comes_back(routine, head, members, &raises_the_counter)).then_some(own)
}

fn local(step: &Step<Nothing>, table: &dyn Table) -> Option<Option<Slot>> {
    match &step.instruction {
        Instruction::Compute(row, _) | Instruction::Load(_, row) if row.can_throw => None,
        Instruction::Compute(row, _) if own::is_own(row) || table.text(row).is_some() => (Written::by(step, table) == Written::Nothing).then_some(None),
        Instruction::Load(..) => Some(None),
        Instruction::Store(place, _) | Instruction::Unset(place) if place.links.iter().all(|link| matches!(link, Link::Index(_) | Link::Append)) => {
            match Written::by(step, table) {
                Written::Slot(slot) => Some(Some(slot)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_raised(before: &[Step<Nothing>], step: &Step<Nothing>, counter: Slot) -> bool {
    let Instruction::Store(place, Operand::Register(value)) = &step.instruction else { return false };
    let Some(Instruction::Compute(row, operands)) = before.iter().rfind(|step| step.into == Some(*value)).map(|step| &step.instruction) else {
        return false;
    };

    place.links.is_empty() && &*row.name == SUM && matches!(&operands[..], [Operand::Slot(slot), Operand::Constant(Constant::Int(1..))] if *slot == counter)
}

fn comes_back(routine: &Routine<Nothing>, head: BlockId, members: &BTreeSet<BlockId>, without: &BTreeSet<BlockId>) -> bool {
    let mut seen = BTreeSet::new();
    let mut pending = vec![head];
    while let Some(block) = pending.pop() {
        for next in routine.blocks[block].end.successors().into_iter().filter(|next| members.contains(next) && !without.contains(next)) {
            if next == head {
                return true;
            }
            if seen.insert(next) {
                pending.push(next);
            }
        }
    }

    false
}
