use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct SideEffectCommand;

impl Rule for SideEffectCommand {
    fn definition(&self) -> Definition {
        Definition {
            code: "side-effect-command",
            reason: "command in a side effect",
            message: "The closure cannot send a command or wait: the SDK refuses it, and a replay does not run the closure. Call it in the workflow with yield.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.commands(&facts.side_effects).into_iter().filter_map(|act| Found::in_zone(facts, &facts.side_effects, act)).collect()
    }
}
