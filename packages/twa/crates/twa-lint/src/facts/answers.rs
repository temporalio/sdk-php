use super::clients::Clients;
use super::handlers::Registered;
use super::moments::Dates;
use super::versions::Versions;
use twa_ir::graph::{End, Nothing, Step};
use twa_ir::questions::{Exits, Reads, Touches};
use twa_ir::values::{Observer, Spot, View};

#[derive(Default)]
pub(super) struct Answers {
    pub reads: Reads,
    pub exits: Exits,
    pub touches: Touches,
    pub registered: Registered,
    pub versions: Versions,
    pub clients: Clients,
    pub dates: Dates,
}

impl Observer for Answers {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        self.reads.step(spot, step, view);
        self.touches.step(spot, step, view);
        self.registered.step(spot, step, view);
        self.versions.step(spot, step, view);
        self.clients.step(spot, step, view);
        self.dates.step(spot, step, view);
    }

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        self.exits.end(spot, end, view);
        self.touches.end(spot, end, view);
        self.versions.end(spot, end, view);
    }
}
