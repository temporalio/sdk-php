use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct HandlerCommand;

impl Rule for HandlerCommand {
    fn definition(&self) -> Definition {
        Definition {
            code: "handler-command",
            reason: "command in a query or a validator",
            message: "A query and a validator cannot send a command or wait: the SDK refuses it, and a replay does not run them. Do it in a signal, in an update or in the workflow method.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let found = |zone| facts.commands(zone).into_iter().filter_map(move |act| Found::in_zone(facts, zone, act));

        found(&facts.queries).chain(found(&facts.validators)).collect()
    }
}
