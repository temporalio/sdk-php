use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct UnboundHandler;

impl Rule for UnboundHandler {
    fn definition(&self) -> Definition {
        Definition {
            code: "unbound-handler",
            reason: "unbound handler",
            message: "The SDK cannot bind a method of another object or of a parent class to the workflow, so each message fails. Give an arrow function, for example fn (string $x) => $this->saga->onCancel($x).",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.foreign_handlers().into_iter().map(|(context, line, method)| Found::in_code(context, line, method)).collect()
    }
}
