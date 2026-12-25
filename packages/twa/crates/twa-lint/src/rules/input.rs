use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use twa_ir::effect::Read;

pub struct Input;

impl Rule for Input {
    fn definition(&self) -> Definition {
        Definition { code: "input", reason: "input", message: "The data can be different in a replay. Read it in an activity.", covers_packages: true }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.replayed_readings(Read::Input).map(Found::of).collect()
    }
}
