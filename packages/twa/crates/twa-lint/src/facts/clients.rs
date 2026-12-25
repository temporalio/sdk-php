use super::{Facts, construct};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Instruction, Line, Nothing, Step};
use twa_ir::values::{Observer, Spot, View};
use twa_php::bind::text;
use twa_temporal::sdk;

#[derive(Default)]
pub(super) struct Clients(Vec<(ContextId, Line, String)>);

impl Facts<'_> {
    pub fn calls_of_clients(&self) -> impl Iterator<Item = &(ContextId, Line, String)> {
        self.answers.clients.0.iter()
    }
}

impl Observer for Clients {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        if &*row.name == sdk::CLIENT_CALL {
            self.0.extend(text(&view.value(&operands[0]).content).map(|name| (spot.context, spot.line, construct(&name))));
        }
    }
}
