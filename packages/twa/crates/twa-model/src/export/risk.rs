use super::own;
use super::sources::Sources;
use crate::table::{Risk, Table};
use twa_ir::graph::{Block, BlockId, End, Instruction, Nothing, Operand, Routine, Step};

pub(super) fn risk(routine: &mut Routine<Nothing>, table: &dyn Table, sources: &Sources) {
    for id in 0..routine.blocks.len() {
        for position in (0..routine.blocks[id].steps.len()).rev() {
            if let Some((risk, operands)) = of(&routine.blocks[id].steps[position], table) {
                split(routine, (id, position), risk, &operands, sources);
            }
        }
    }
}

fn of(step: &Step<Nothing>, table: &dyn Table) -> Option<(Risk, Vec<Operand>)> {
    let Instruction::Compute(row, operands) = &step.instruction else { return None };
    let is_known = operands.iter().skip(1).all(|operand| matches!(operand, Operand::Constant(_)));

    Some((table.text(row)?.risk.filter(|_| !is_known)?, operands.clone()))
}

fn split(routine: &mut Routine<Nothing>, (id, position): (BlockId, usize), risk: Risk, operands: &[Operand], sources: &Sources) {
    let (question, error) = (routine.registers, routine.registers + 1);
    routine.registers += 2;
    let next = routine.blocks.len();
    let block = &mut routine.blocks[id];
    let rest = block.steps.split_off(position);
    let line = rest[0].line;
    let made = |into, text| Step { into: Some(into), instruction: own::compute(&own::given(text), operands.to_vec()), line };
    block.steps.push(made(question, risk.question));
    let end = std::mem::replace(&mut block.end, End::Branch { condition: Operand::Register(question), then: next, otherwise: next + 1 });
    let after = |steps, end| Block { steps, end, line, handler: block.handler, error: None, abandon: block.abandon };
    let placed = own::placed(Operand::Register(error), sources.text(line));
    let raise = vec![made(error, risk.error), Step { into: Some(error), instruction: placed, line }];
    let blocks = [after(raise, End::Throw(Operand::Register(error))), after(rest, end)];
    routine.blocks.extend(blocks);
}
