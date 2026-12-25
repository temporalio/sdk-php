use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct ValidatorState;

impl Rule for ValidatorState {
    fn definition(&self) -> Definition {
        Definition {
            code: "validator-state",
            reason: "state in a validator",
            message: "A replay does not run a validator, so the data of the workflow is different after it. Write the data in the update handler.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.writes_outside(&facts.validators).into_iter().filter_map(|act| Found::in_zone(facts, &facts.validators, act)).collect()
    }
}
