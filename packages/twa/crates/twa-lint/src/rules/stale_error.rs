use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct StaleError;

impl Rule for StaleError {
    fn definition(&self) -> Definition {
        Definition {
            code: "stale-error",
            reason: "stale error",
            message: "PHP keeps one last error for all workflows of the worker process, and a different workflow can change it before this read. Read it directly after the call that can fail, with no yield between.",
            covers_packages: false,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.errors_of_others().iter().map(Found::of).collect()
    }
}
