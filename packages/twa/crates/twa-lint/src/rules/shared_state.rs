use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use twa_ir::effect::Read;

pub struct SharedState;

impl Rule for SharedState {
    fn definition(&self) -> Definition {
        Definition {
            code: "shared-state",
            reason: "shared state",
            message: "All workflows of the worker process use the same data, and a replay finds it changed. Keep the data in the workflow object.",
            covers_packages: false,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let changed = facts.changed_globals().into_iter().map(|(context, line, construct)| Found::in_code(context, line, construct));

        facts.replayed_readings(Read::SharedState).map(Found::of).chain(changed).collect()
    }
}
