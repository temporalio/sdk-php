use crate::facts::{Facts, Lost};
use crate::rule::{Definition, Found, Rule};

pub struct UnusedGenerator;

impl Rule for UnusedGenerator {
    fn definition(&self) -> Definition {
        Definition {
            code: "unused-generator",
            reason: "unused generator",
            message: "The function has a yield, so this call only makes a generator and runs no line of the function. Write yield or yield from before it.",
            covers_packages: false,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.lost(Lost::Generator).into_iter().map(Found::by_act).collect()
    }
}
