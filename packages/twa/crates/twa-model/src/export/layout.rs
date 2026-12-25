use super::last::ends_a_block;
use twa_ir::graph::{BlockId, End, Nothing, Routine};

pub(super) struct Layout {
    pub order: Vec<BlockId>,
    uses: Vec<usize>,
}

impl Layout {
    pub fn new(routine: &Routine<Nothing>, is_condition: bool) -> Self {
        let mut layout = Self { order: vec![], uses: vec![0; routine.blocks.len()] };
        let mut is_seen = vec![false; routine.blocks.len()];
        let mut pending = vec![0];
        while let Some(id) = pending.pop() {
            if std::mem::replace(&mut is_seen[id], true) {
                continue;
            }
            layout.order.push(id);
            let block = &routine.blocks[id];
            let runs_command = block.steps.last().is_some_and(ends_a_block);
            let is_wait = matches!(block.end, End::Suspend { .. });
            let is_last = is_condition && (is_wait || matches!(block.end, End::Throw(_)));
            if is_last {
                continue;
            }
            let raises = runs_command || is_wait || matches!(block.end, End::Throw(_));
            let weight = if (runs_command || is_wait) && !is_condition { 2 } else { 1 };
            let own = block.end.successors().into_iter().map(|next| (next, weight));
            let successors: Vec<_> = own.chain(block.handler.filter(|_| raises).map(|handler| (handler, 2))).collect();
            for (next, weight) in successors.into_iter().rev() {
                layout.uses[next] += weight;
                pending.push(next);
            }
        }

        layout
    }

    pub fn is_leader(&self, block: BlockId) -> bool {
        block == 0 || self.uses[block] > 1
    }

    pub fn leaders(&self) -> impl Iterator<Item = BlockId> {
        self.order.iter().copied().filter(|block| self.is_leader(*block))
    }
}
