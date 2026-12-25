use super::Facts;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::Line;
use twa_ir::questions::Reading;
use twa_temporal::sdk;

impl Facts<'_> {
    pub fn readings(&self, read: Read) -> impl Iterator<Item = &Reading> {
        self.answers.reads.found.iter().filter(move |reading| reading.read == read && sdk::method(&reading.row).is_none())
    }

    pub fn replayed_readings(&self, read: Read) -> impl Iterator<Item = &Reading> {
        self.readings(read).filter(|reading| self.is_replayed(reading) && !self.stays_in_a_package(reading))
    }

    pub(super) fn is_replayed(&self, reading: &Reading) -> bool {
        !self.only_in_queries.contains(&reading.context)
    }

    pub fn exits(&self) -> impl Iterator<Item = (ContextId, Line)> {
        self.answers.exits.found.iter().copied()
    }
}
