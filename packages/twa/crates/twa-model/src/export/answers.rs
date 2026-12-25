use super::own::{self, GUESS};
use super::question::{Question, Reader};
use super::writes::{Others, Written};
use crate::table::Table;
use std::collections::BTreeMap;
use twa_ir::engine::Live;
use twa_ir::graph::{BlockId, Instruction, Nothing, Operand, Place, Register, Routine, Slot, Step};

pub(super) fn keep(routine: &mut Routine<Nothing>, asked: &[BlockId], table: &dyn Table, others: &Others) {
    let cells = Live::new(routine, &[]);
    let mut questions: BTreeMap<String, Vec<(BlockId, Question)>> = BTreeMap::new();
    for block in asked {
        let (guess, steps) = routine.blocks[*block].steps.split_last().expect("a guess");
        let value = guess.instruction.operands()[0];
        if let Some(question) = (Reader { table, cells: &cells, steps }).question(value) {
            questions.entry(question.text.clone()).or_default().push((*block, question));
        }
    }
    let questions: Vec<_> = questions.into_values().collect();
    let mut kept = routine.clone();
    let slots = write(&mut kept, &questions, table, others);
    let live = Live::new(&kept, &(0..kept.blocks.len()).collect::<Vec<_>>());
    let is_read_later = |slot: Slot, block: BlockId| kept.blocks[block].end.successors().into_iter().any(|next| live.has_slot(next, slot));
    let pairs = questions.into_iter().zip(slots);
    let questions: Vec<_> = pairs.filter(|(asks, slot)| asks.iter().any(|(block, _)| is_read_later(*slot, *block))).map(|(asks, _)| asks).collect();
    write(routine, &questions, table, others);
}

fn write(routine: &mut Routine<Nothing>, questions: &[Vec<(BlockId, Question)>], table: &dyn Table, others: &Others) -> Vec<Slot> {
    let mut slots = vec![];
    for asks in questions {
        let slot = routine.slots.len();
        routine.slots.push(format!("answer_{slot}").into());
        forget(routine, slot, &asks[0].1, table, others);
        for (block, question) in asks {
            ask(routine, *block, slot, question.is_opposite);
        }
        slots.push(slot);
    }

    slots
}

fn forget(routine: &mut Routine<Nothing>, slot: Slot, question: &Question, table: &dyn Table, others: &Others) {
    for block in &mut routine.blocks {
        let is_changed = question.changes_at(block, others);
        let mut steps = vec![];
        if question.reads(block.error) {
            steps.push(store(slot, Operand::NULL));
        }
        for step in std::mem::take(&mut block.steps) {
            if question.reads(step.into) || question.changes_by(&Written::by(&step, table), others) {
                steps.push(store(slot, Operand::NULL));
            }
            steps.push(step);
        }
        if is_changed {
            steps.push(store(slot, Operand::NULL));
        }
        block.steps = steps;
    }
}

fn ask(routine: &mut Routine<Nothing>, block: BlockId, slot: Slot, is_opposite: bool) {
    let (known, opposite) = (routine.registers, routine.registers + 1);
    routine.registers += 2;
    let steps = &mut routine.blocks[block].steps;
    let position = steps.iter().rposition(|step| own::is(step, GUESS)).expect("a guess");
    let Step { into: Some(answer), instruction: Instruction::Compute(_, operands), line } = &mut steps[position] else { unreachable!("a guess") };
    let (answer, line) = (*answer, *line);
    let value = std::mem::replace(&mut operands[0], Operand::Register(known));
    let name = if is_opposite { own::KNOWN_OPPOSITE } else { own::KNOWN };
    let step = |into: Register, name, operands| Step { into: Some(into), instruction: own::compute(name, operands), line };
    steps.insert(position, step(known, name, vec![Operand::Slot(slot), value]));
    if is_opposite {
        steps.push(step(opposite, own::OPPOSITE, vec![Operand::Register(answer)]));
    }
    steps.push(store(slot, Operand::Register(if is_opposite { opposite } else { answer })));
}

fn store(slot: Slot, value: Operand) -> Step<Nothing> {
    Step { into: None, instruction: Instruction::Store(Place::slot(slot), value), line: 0 }
}
