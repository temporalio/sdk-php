use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::values::Bound;

pub(crate) fn followed(bound: &Bound, entries: impl IntoIterator<Item = ContextId>) -> BTreeSet<ContextId> {
    let mut all = BTreeSet::new();
    let mut open: Vec<_> = entries.into_iter().collect();
    while let Some(context) = open.pop() {
        if all.insert(context) {
            let own = bound.routine(context);
            open.extend(own.calls.values().chain(own.defaults.values()).flatten());
        }
    }

    all
}
