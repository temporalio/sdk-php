use super::{Asked, side_effect};
use crate::sdk;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Instruction, Site};
use twa_ir::questions::Ways;
use twa_ir::values::Cell;

pub fn conditions(asked: &Asked) -> BTreeMap<Site, BTreeSet<Cell>> {
    let mut conditions = BTreeMap::<Site, BTreeSet<Cell>>::new();
    for own in asked.bound.routines() {
        for (place, contexts) in &own.calls {
            let Instruction::Compute(row, _) = &own.routine.blocks[place.block].steps[place.step].instruction else { continue };
            if !sdk::method(&row.name).is_some_and(|method| method.awaits) {
                continue;
            }
            let functions: Vec<_> = contexts.iter().map(|context| asked.bound.routine(*context).key.function).collect();
            let inside = Ways::new(&asked.bound, &functions, side_effect::is_closure);
            let read = inside.contexts().flat_map(|context| asked.touches.of(context)).flat_map(|touch| &touch.read).cloned();
            conditions.entry(own.sites[place.block][place.step]).or_default().extend(read);
        }
    }

    conditions
}
