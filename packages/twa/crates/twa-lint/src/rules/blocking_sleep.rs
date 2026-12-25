use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use twa_ir::effect::Read;

pub struct BlockingSleep;

impl Rule for BlockingSleep {
    fn definition(&self) -> Definition {
        Definition {
            code: "blocking-sleep",
            reason: "blocking sleep",
            message: "It stops the worker process and all its workflows. Use yield Workflow::timer().",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.readings(Read::Pause).map(Found::of).collect()
    }
}
