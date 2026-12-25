use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct SideEffectFailure;

impl Rule for SideEffectFailure {
    fn definition(&self) -> Definition {
        Definition {
            code: "side-effect-failure",
            reason: "failure in a side effect",
            message: "The SDK records no result for a closure that throws, so the workflow task fails and the workflow cannot catch the error. Catch the error in the closure and return a value.",
            covers_packages: false,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.failures(&facts.side_effects).into_iter().filter_map(|act| Found::in_zone(facts, &facts.side_effects, act)).collect()
    }
}
