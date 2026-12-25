use super::{Facts, side_effect};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Instruction, Site};
use twa_ir::questions::Ways;
use twa_ir::values::Cell;
use twa_temporal::sdk;

impl Facts<'_> {
    pub fn conditions(&self) -> BTreeMap<Site, BTreeSet<Cell>> {
        let mut conditions = BTreeMap::<Site, BTreeSet<Cell>>::new();
        for own in self.bound.routines() {
            for (place, contexts) in &own.calls {
                let Instruction::Compute(row, _) = &own.routine.blocks[place.block].steps[place.step].instruction else { continue };
                if !sdk::method(&row.name).is_some_and(|method| method.awaits) {
                    continue;
                }
                let functions: Vec<_> = contexts.iter().map(|context| self.bound.routine(*context).key.function).collect();
                let inside = Ways::new(&self.bound, &functions, side_effect::is_closure);
                let read = inside.contexts().flat_map(|context| self.touches.of(context)).flat_map(|touch| &touch.read).cloned();
                conditions.entry(own.sites[place.block][place.step]).or_default().extend(read);
            }
        }

        conditions
    }
}
