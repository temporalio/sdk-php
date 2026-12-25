use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct Destructor;

impl Rule for Destructor {
    fn definition(&self) -> Definition {
        Definition {
            code: "destructor",
            reason: "destructor",
            message: "PHP decides when the destructor of this object sends the command. Move the command to a method and call the method in the workflow.",
            covers_packages: false,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let commands = facts.commands_of_destructors().into_iter();

        commands.map(|own| Found { then: own.way, unknown: own.unknown, ..Found::in_code(own.context, own.line, own.construct) }).collect()
    }
}
