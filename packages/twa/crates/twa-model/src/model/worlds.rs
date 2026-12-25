use super::{Model, World};
use crate::checks::{self, Check};

const CANCELLABLE: (&str, &str) = ("Cancellable", "TRUE");
const MINIMUM_VERSIONS: (&str, &str) = ("MinimumVersions", "TRUE");
const EACH_MESSAGE: (&str, &str) = ("MaxMessages", "Cardinality(Signals \\cup Updates)");
const NO_FAILURE: (&str, &str) = ("Errors(name, limits)", "{}");

impl Model {
    pub fn after_cancel(&self) -> Self {
        self.changed(&[CANCELLABLE, NO_FAILURE], checks::after_cancel(&self.facts))
    }

    pub fn with_cancel(&self, checks: Vec<Check>) -> Self {
        self.changed(&[CANCELLABLE], checks)
    }

    pub fn with_minimum_versions(&self, checks: Vec<Check>) -> Self {
        self.changed(&[MINIMUM_VERSIONS], checks)
    }

    pub fn without_failures(&self, checks: Vec<Check>) -> Self {
        self.changed(&[NO_FAILURE], checks)
    }

    pub fn with_checks(&self, checks: Vec<Check>) -> Self {
        self.changed(&[], checks)
    }

    pub fn with_each_message_once(&self) -> Self {
        self.changed(&[EACH_MESSAGE], vec![checks::finishes_after_each_message()])
    }

    pub fn with_exceptions(&self, checks: Vec<Check>) -> Option<Self> {
        let world = World { program: self.exceptions.clone()?, ..self.world.clone() };

        Some(Self { world, ..self.clone() }.with_checks(checks))
    }

    pub fn with_pairs(&self, checks: Vec<Check>) -> Option<Self> {
        Some(Self { world: self.pairs.clone()?, ..self.clone() }.with_checks(checks))
    }

    fn changed(&self, changes: &[(&str, &str)], checks: Vec<Check>) -> Self {
        let mut world = self.world.clone();
        for (name, value) in &mut world.definitions {
            if let Some((_, new)) = changes.iter().find(|(changed, _)| changed == name) {
                *value = (*new).into();
            }
        }
        let rest = Self { unknown: self.unknown.clone(), facts: self.facts.clone(), ..Self::default() };

        Self::with(world, checks, rest)
    }
}
