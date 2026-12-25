mod compared;
mod identified;

use crate::facts::{Facts, Reached, is_an_identity};
use crate::rule::{ARGUMENT, Definition, Found, Rule};
use compared::Compared;
use identified::Identified;
use twa_ir::effect::Read;

pub struct Environment;

struct Source {
    read: Read,
    unknown: &'static str,
    message: &'static str,
}

const PROCESS: &str = "The value can be different in another worker process. Read it in an activity.";
const SOURCES: [Source; 2] = [
    Source { read: Read::Environment, unknown: ARGUMENT, message: PROCESS },
    Source {
        read: Read::TimeZone,
        unknown: ARGUMENT,
        message: "The time zone can be different in another worker process. Give a constant DateTimeZone, or call setTimezone() with it before format().",
    },
];

impl Rule for Environment {
    fn definition(&self) -> Definition {
        Definition { code: "environment", reason: "environment", message: PROCESS, covers_packages: false }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let environment = &SOURCES[0];
        let mut found: Vec<_> = SOURCES.iter().flat_map(|source| source.reached(facts.influence(&Compared { facts, source }))).collect();
        if facts.readings(Read::Environment).any(|reading| is_an_identity(&reading.row)) {
            found.extend(environment.reached(facts.influence(&Identified(Compared { facts, source: environment }))));
        }

        found
    }
}

impl Source {
    fn reached(&self, reached: Reached) -> impl Iterator<Item = Found> {
        let message = Some(self.message);

        reached.into_iter().map(move |((context, line, construct), unknown)| Found { unknown, message, ..Found::in_code(context, line, construct) })
    }
}
