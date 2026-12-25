use super::outcome::{Outcome, Verdict};
use crate::checks::{Check, Kind};
use std::collections::BTreeSet;

pub fn name(outcomes: &mut [Outcome], checks: &[Check], claims: &BTreeSet<String>) {
    let reaches = |outcome: &Outcome| checks.iter().any(|check| check.name == outcome.check && check.kind == Kind::Reaches);
    for outcome in outcomes.iter_mut().filter(|_| !claims.is_empty()) {
        if outcome.verdict == Verdict::Violated && reaches(outcome) {
            outcome.verdict = Verdict::Possible;
            outcome.reasons.extend(claims.iter().cloned());
        } else if outcome.verdict == Verdict::Holds {
            outcome.reasons.extend(claims.iter().map(|claim| format!("The verdict trusts {claim}.")));
        }
    }
}
