use twa_ir::graph::{Block, BlockId, End, Nothing, Routine};

pub(super) fn thread(routine: &mut Routine<Nothing>) {
    let targets: Vec<_> = (0..routine.blocks.len()).map(|block| target(routine, block)).collect();
    for block in &mut routine.blocks {
        block.handler = block.handler.map(|handler| targets[handler]);
        match &mut block.end {
            End::Jump(next) | End::Suspend { next, .. } => *next = targets[*next],
            End::Branch { then, otherwise, .. } => {
                *then = targets[*then];
                *otherwise = targets[*otherwise];
            }
            End::Return(_) | End::Throw(_) | End::Exit(_) => {}
        }
    }
}

fn target(routine: &Routine<Nothing>, block: BlockId) -> BlockId {
    let mut target = block;
    for _ in &routine.blocks {
        match &routine.blocks[target] {
            Block { steps, end: End::Jump(next), error: None, .. } if steps.is_empty() => target = *next,
            _ => break,
        }
    }

    target
}
