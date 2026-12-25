use super::own;
use super::sources::Sources;
use crate::table::Table;
use std::rc::Rc;
use twa_ir::graph::{Block, BlockId, End, Instruction, Nothing, Operand, Routine, Row, Step};

pub(super) fn raise(routine: &mut Routine<Nothing>, table: &dyn Table, sources: &Sources) {
    let mut id = 0;
    while id < routine.blocks.len() {
        let mut errors = routine.blocks[id].steps.iter().map(|step| error(step, table));
        if let Some((position, error)) = errors.by_ref().enumerate().find_map(|(position, error)| Some((position, error?))) {
            split(routine, id, position, error, sources);
        }
        id += 1;
    }
}

pub(super) fn quiet(row: &Row) -> Rc<Row> {
    Rc::new(Row { can_throw: false, ..row.clone() })
}

pub(super) fn assumption(row: &Row, place: &str) -> String {
    format!("{} at {place} raises no error", row.name)
}

fn error(step: &Step<Nothing>, table: &dyn Table) -> Option<&'static str> {
    match &step.instruction {
        Instruction::Compute(row, _) | Instruction::Load(_, row) if row.can_throw => table.text(row)?.error,
        _ => None,
    }
}

fn split(routine: &mut Routine<Nothing>, id: BlockId, position: usize, text: &str, sources: &Sources) {
    let (error, is_raised, loaded) = (routine.registers, routine.registers + 1, routine.registers + 2);
    routine.registers += 3;
    let next = routine.blocks.len();
    let block = &mut routine.blocks[id];
    let mut rest = block.steps.split_off(position);
    let Step { into, instruction, line } = rest.remove(0);
    let mut push = |into: Option<_>, instruction| block.steps.push(Step { into, instruction, line });
    let (row, operands) = match instruction {
        Instruction::Compute(row, operands) => {
            push(Some(error), own::compute(&own::given(text), operands.clone()));
            push(None, own::compute(own::ASSUME, vec![Operand::Register(error), Operand::text(assumption(&row, sources.text(line)))]));

            (row, operands)
        }
        Instruction::Load(place, row) => {
            push(Some(loaded), Instruction::Load(place, own::row(own::COPY)));
            push(Some(error), own::compute(&own::given(text), vec![Operand::Register(loaded)]));

            (row, vec![Operand::Register(loaded)])
        }
        _ => unreachable!("a step that raises"),
    };
    push(Some(is_raised), own::compute(own::RAISED, vec![Operand::Register(error)]));
    rest.insert(0, Step { into, instruction: Instruction::Compute(quiet(&row), operands), line });
    let end = std::mem::replace(&mut block.end, End::Branch { condition: Operand::Register(is_raised), then: next, otherwise: next + 1 });
    let after = |steps, end| Block { steps, end, line, handler: block.handler, error: None, abandon: block.abandon };
    let placed = Step { into: Some(error), instruction: own::placed(Operand::Register(error), sources.text(line)), line };
    let blocks = [after(vec![placed], End::Throw(Operand::Register(error))), after(rest, end)];
    routine.blocks.extend(blocks);
}
