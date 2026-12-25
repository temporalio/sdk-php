use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct SideEffectState;

impl Rule for SideEffectState {
    fn definition(&self) -> Definition {
        Definition {
            code: "side-effect-state",
            reason: "state in a side effect",
            message: "A replay does not run the closure, so this write does not occur again and the data is different. Return the value from the closure and write it after the yield.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.writes_outside(&facts.side_effects).into_iter().filter_map(|act| Found::in_zone(facts, &facts.side_effects, act)).collect()
    }
}
