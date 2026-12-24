use super::{Audited, Facts, StandardCheck};
use crate::audit::without;
use crate::error::Result;
use crate::rules::{Check, FINISHED, Failure, Test};
use crate::{Outcome, Verdict};

pub const NAME: &str = "StandardFinishes";
const RUNNING: &str = "running";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    assertion: Some("assertFinishes"),
    checks: |facts| {
        let formula = format!("([]<>~CanDeliver \\/ []<><<HasDelivered>>_(DeliveryProgress(state))) => (<>({}) \\/ <>[]WaitsForAMessage)", goal(facts));
        let failure = Failure::Message("A run of the workflow does not finish when each signal and update of the world arrives.".into());
        vec![Check::standard(NAME, formula, true, true, failure, Test::Finishes)]
    },
    read,
    ..StandardCheck::PLAIN
};

pub fn goal(facts: &Facts) -> String {
    if facts.bounded { format!("({FINISHED}) \\/ Cut(state)") } else { format!("({FINISHED})") }
}

fn read(audited: &Audited, outcome: &mut Outcome) -> Result<()> {
    if outcome.verdict == Verdict::Violated && !audited.left_out.is_empty() && outcome.trace.last().is_some_and(|step| step.status == RUNNING) {
        outcome.verdict = Verdict::Undetermined;
        outcome.message = Some(format!("A run of the workflow does not finish in the world of the audit.{}", without(audited.left_out)));
    }

    Ok(())
}
