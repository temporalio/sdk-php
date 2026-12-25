use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use twa_ir::effect::Read;

pub struct Random;

impl Rule for Random {
    fn definition(&self) -> Definition {
        Definition {
            code: "random",
            reason: "random value",
            message: "The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect().",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.replayed_readings(Read::Random).map(Found::of).collect()
    }
}
