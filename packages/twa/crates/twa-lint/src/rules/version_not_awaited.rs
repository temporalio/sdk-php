use crate::facts::{Facts, VersionUse};
use crate::rule::{Definition, Found, Rule};
use twa_ir::graph::Name;

const CONSTRUCT: &str = "Temporal\\Workflow::getVersion()";
const OTHER_VALUE: &str = "a value that can be different";

pub struct VersionNotAwaited;

impl Rule for VersionNotAwaited {
    fn definition(&self) -> Definition {
        Definition {
            code: "version-not-awaited",
            reason: "version with no yield",
            message: "This code uses the promise and not the version, so the version has no effect. Write yield Workflow::getVersion().",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let unknown = |own: &VersionUse| (!own.is_certain).then(|| Name::from(OTHER_VALUE));

        facts.uses_of_a_version_promise().iter().map(|own| Found { unknown: unknown(own), ..Found::in_code(own.context, own.line, CONSTRUCT.into()) }).collect()
    }
}
