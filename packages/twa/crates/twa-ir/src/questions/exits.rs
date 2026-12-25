use crate::context::ContextId;
use crate::graph::{End, Line, Nothing, Step};
use crate::values::{Observer, Spot, View};
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub struct Exits {
    pub found: BTreeSet<(ContextId, Line)>,
}

impl Observer for Exits {
    fn step(&mut self, _: Spot, _: &Step<Nothing>, _: &dyn View) {}

    fn end(&mut self, spot: Spot, end: &End, _: &dyn View) {
        if matches!(end, End::Exit(_)) {
            self.found.insert((spot.context, spot.line));
        }
    }
}
