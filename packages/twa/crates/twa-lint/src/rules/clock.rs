use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use twa_ir::effect::Read;
use twa_ir::questions::Reading;

const NO_DATE: &str = "An argument with no full date reads the clock, and the time is different in a replay. Use Workflow::now().";

pub struct Clock;

impl Rule for Clock {
    fn definition(&self) -> Definition {
        Definition { code: "clock", reason: "wall clock", message: "The time is different in a replay. Use Workflow::now().", covers_packages: true }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.replayed_readings(Read::Clock).map(found).collect()
    }
}

fn found(reading: &Reading) -> Found {
    Found { message: (!reading.is_certain).then_some(NO_DATE), ..Found::of(reading) }
}
