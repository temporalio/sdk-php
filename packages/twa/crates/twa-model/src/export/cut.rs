use super::last::ends_a_block;
use super::own::{self, CUT};
use twa_ir::graph::{Block, End, Nothing, Routine};

pub(super) fn cut(routine: &mut Routine<Nothing>) {
    let mut id = 0;
    while id < routine.blocks.len() {
        let next = routine.blocks.len();
        let block = &mut routine.blocks[id];
        let is_last = |position: usize| position + 1 == block.steps.len() && own::is(&block.steps[position], CUT);
        if let Some(position) = block.steps.iter().position(ends_a_block).filter(|position| !is_last(*position)) {
            let steps = block.steps.split_off(position + 1);
            let end = std::mem::replace(&mut block.end, End::Jump(next));
            let line = steps.first().map_or(block.line, |step| step.line);
            let rest = Block { steps, end, line, handler: block.handler, error: None, abandon: block.abandon };
            routine.blocks.push(rest);
        }
        id += 1;
    }
}
