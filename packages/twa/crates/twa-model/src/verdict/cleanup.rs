use super::outcome::{Outcome, Verdict};
use crate::checks::CLEANUP_RUNS_AFTER_CANCEL;
use std::collections::BTreeSet;

const OPEN: [Verdict; 2] = [Verdict::Holds, Verdict::Undetermined];

pub fn needs_known_calls(outcomes: &mut [Outcome], unknown: &BTreeSet<String>) {
    let is_open = |outcome: &&mut Outcome| outcome.check == CLEANUP_RUNS_AFTER_CANCEL && OPEN.contains(&outcome.verdict);
    for outcome in outcomes.iter_mut().filter(is_open).filter(|_| !unknown.is_empty()) {
        outcome.verdict = Verdict::Undetermined;
        outcome.reasons.extend(unknown.iter().map(|call| format!("The tool does not know a call in the cleanup: {call}.")));
    }
}
