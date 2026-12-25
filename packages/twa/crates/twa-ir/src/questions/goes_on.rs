use crate::graph::{BlockId, End, Nothing, Routine};
use std::collections::BTreeSet;

pub fn goes_on(routine: &Routine<Nothing>, block: BlockId) -> bool {
    let after = |block: BlockId| {
        let (mut found, mut pending) = (BTreeSet::new(), routine.blocks[block].end.successors());
        while let Some(next) = pending.pop() {
            if found.insert(next) {
                pending.extend(routine.blocks[next].end.successors());
            }
        }

        found
    };
    let mut reached = after(block);
    reached.insert(block);

    reached.into_iter().any(|own| matches!(routine.blocks[own].end, End::Return(_) | End::Throw(_)) || after(own).contains(&own))
}
