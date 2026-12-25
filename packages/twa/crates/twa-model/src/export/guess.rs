use super::loops::Loops;
use super::open::Open;
use super::own;
use super::sources::Sources;
use crate::table::Table;
use std::collections::BTreeMap;
use twa_ir::graph::{Block, BlockId, End, Instruction, Line, Nothing, Operand, Place, Register, Routine, Slot, Step};

pub(super) fn guess(routine: &mut Routine<Nothing>, table: &dyn Table, is_condition: bool, sources: &Sources) -> Vec<BlockId> {
    let open = Open::new(routine, table);
    let asked: Vec<_> = (0..routine.blocks.len()).filter(|block| is_asked(&routine.blocks[*block].end, &open, is_condition)).collect();
    let loops = Loops::new(routine);
    let mut counters: BTreeMap<BlockId, Slot> = BTreeMap::new();
    let mut can_last = vec![];
    for block in asked {
        let answer = register(routine);
        let line = routine.blocks[block].line;
        let mut end = routine.blocks[block].end.clone();
        let value = match &mut end {
            End::Branch { condition, then, otherwise } => {
                let value = std::mem::replace(condition, Operand::Register(answer));
                if let Some((head, position)) = loops.exit(block, [*then, *otherwise]).filter(|(head, _)| loops.can_go_round_in_one_task(routine, *head)) {
                    let counter = *counters.entry(head).or_insert_with(|| counter(routine));
                    let next = if position == 0 { then } else { otherwise };
                    *next = counted(routine, counter, (&value, *next), line, sources);
                } else {
                    can_last.push(block);
                }

                value
            }
            End::Return(value) => std::mem::replace(value, Operand::Register(answer)),
            _ => continue,
        };
        let step = Step { into: Some(answer), instruction: own::compute(own::GUESS, vec![value]), line };
        routine.blocks[block].steps.push(step);
        routine.blocks[block].end = end;
    }
    for (head, counter) in counters {
        let start = routine.blocks.len();
        for (id, block) in routine.blocks.iter_mut().enumerate() {
            if !loops.has(head, id) {
                enter(&mut block.end, head, start);
            } else if matches!(block.end, End::Suspend { .. }) {
                block.steps.push(store(counter, Operand::int(0)));
            }
        }
        routine.blocks.push(plain(vec![store(counter, Operand::int(0))], End::Jump(head), 0));
    }

    can_last
}

fn is_asked(end: &End, open: &Open<'_>, is_condition: bool) -> bool {
    match end {
        End::Branch { condition, .. } => open.has(condition),
        End::Return(value) => is_condition && open.has(value),
        _ => false,
    }
}

fn counted(routine: &mut Routine<Nothing>, counter: Slot, (value, next): (&Operand, BlockId), line: Line, sources: &Sources) -> BlockId {
    let (count, is_over) = (register(routine), register(routine));
    let reason = format!("more than 2 rounds of the loop at {} in one workflow task", sources.text(line));
    let cut = Step { into: None, instruction: own::compute(own::CUT, vec![Operand::text(reason)]), line };
    let block = routine.blocks.len();
    routine.blocks.push(plain(vec![cut], End::Exit(Operand::ABSENT), line));
    let steps = vec![
        Step { into: Some(count), instruction: own::compute(own::ROUND, vec![Operand::Slot(counter), value.clone()]), line },
        store(counter, Operand::Register(count)),
        Step { into: Some(is_over), instruction: own::compute(own::OVER, vec![Operand::Register(count)]), line },
    ];
    routine.blocks.push(plain(steps, End::Branch { condition: Operand::Register(is_over), then: block, otherwise: next }, line));

    block + 1
}

pub(super) fn enter(end: &mut End, head: BlockId, start: BlockId) {
    let targets = match end {
        End::Jump(next) | End::Suspend { next, .. } => vec![next],
        End::Branch { then, otherwise, .. } => vec![then, otherwise],
        End::Return(_) | End::Throw(_) | End::Exit(_) => vec![],
    };
    targets.into_iter().filter(|next| **next == head).for_each(|next| *next = start);
}

fn register(routine: &mut Routine<Nothing>) -> Register {
    routine.registers += 1;

    routine.registers - 1
}

fn counter(routine: &mut Routine<Nothing>) -> Slot {
    let slot = routine.slots.len();
    routine.slots.push(format!("rounds_{slot}").into());

    slot
}

fn store(slot: Slot, value: Operand) -> Step<Nothing> {
    Step { into: None, instruction: Instruction::Store(Place::slot(slot), value), line: 0 }
}

fn plain(steps: Vec<Step<Nothing>>, end: End, line: Line) -> Block<Nothing> {
    Block { steps, end, line, handler: None, error: None, abandon: None }
}
