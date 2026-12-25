use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct ProcessEnd;

impl Rule for ProcessEnd {
    fn definition(&self) -> Definition {
        Definition {
            code: "process-end",
            reason: "end of the process",
            message: "It stops the PHP process of the worker, so the workflow task fails each time and the workflow does not go on. Throw an ApplicationFailure to fail the workflow, or return to finish it.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.exits().map(|(context, line)| Found::in_code(context, line, "exit".into())).collect()
    }
}
