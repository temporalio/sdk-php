use super::can_finish::needs_messages;
use super::{Audited, Facts, StandardCheck};
use crate::audit::without;
use crate::error::Result;
use crate::rules::{Check, FINISHED, Failure, MESSAGES_ADVICE, Test};
use crate::{Outcome, Verdict};

pub const NAME: &str = "StandardFinishes";
const RUNNING: &str = "running";
const DELIVERED: &str = "([]<>~CanDeliver \\/ []<><<HasDelivered>>_(DeliveryProgress(state)))";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    assertion: Some("assertFinishes"),
    checks: |facts| {
        let formula = format!("{DELIVERED} => (<>({}) \\/ <>[]WaitsForAMessage)", goal(facts));
        let failure = Failure::Message("A run of the workflow does not finish when each signal and update of the world arrives.".into());
        vec![Check::standard(NAME, formula, true, true, failure, Test::Finishes)]
    },
    read,
    ..StandardCheck::PLAIN
};

pub fn after_each_message() -> String {
    format!("{DELIVERED} => <>({FINISHED})")
}

pub fn goal(facts: &Facts) -> String {
    if facts.bounded { format!("({FINISHED}) \\/ Cut(state)") } else { format!("({FINISHED})") }
}

fn read(audited: &mut Audited, outcome: &mut Outcome) -> Result<()> {
    if outcome.verdict == Verdict::Violated && !audited.left_out.is_empty() && outcome.trace.last().is_some_and(|step| step.status == RUNNING) {
        outcome.verdict = Verdict::Undetermined;
        outcome.message = Some(format!("A run of the workflow does not finish in the world of the audit.{}", without(audited.left_out)));
    }
    if !audited.left_out.is_empty() && needs_messages(outcome) {
        outcome.message = outcome.message.as_ref().map(|message| message.replace(MESSAGES_ADVICE, &without(audited.left_out)));
    }

    Ok(())
}
