use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct Output;

impl Rule for Output {
    fn definition(&self) -> Definition {
        Definition {
            code: "output",
            reason: "output",
            message: "Each replay does it again. Use an activity, or Workflow::getLogger() for a log.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.repeated_outputs().map(Found::of).collect()
    }
}
