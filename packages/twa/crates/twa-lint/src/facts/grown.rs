use super::Facts;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::Site;
use twa_ir::values::Cell;

impl Facts<'_> {
    pub(super) fn grown<'c>(&self, context: ContextId, change: Site, cells: &'c BTreeSet<Cell>) -> impl Iterator<Item = &'c Cell> {
        cells.iter().filter(move |cell| self.can_have_old_data(context, change, cell))
    }

    fn can_have_old_data(&self, context: ContextId, change: Site, cell: &Cell) -> bool {
        let own = self.bound.routine(context);
        let is_new = |site: &Site| {
            self.touches.at(context, *site).is_some_and(|touch| {
                touch.fixed.is_some() && touch.written.as_ref().is_some_and(|reached| reached.is_certain && reached.is_whole && reached.cells.contains(cell))
            })
        };
        let (mut seen, mut pending) = (BTreeSet::from([0]), vec![0]);
        while let Some(id) = pending.pop() {
            let before = own.sites[id].iter().take_while(|site| **site != change);
            let is_change_here = own.sites[id].contains(&change);
            let is_made_again = before.clone().any(is_new);
            if is_change_here && !is_made_again {
                return true;
            }
            let block = &own.routine.blocks[id];
            let next = if is_made_again { vec![] } else { block.end.successors() };
            pending.extend(next.into_iter().chain(block.handler).filter(|next| seen.insert(*next)));
        }

        false
    }
}
