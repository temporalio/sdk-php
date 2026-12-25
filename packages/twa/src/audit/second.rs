use super::deepen::Deepening;
use super::worlds::Worlds;
use crate::checks::{can_finish, starts};
use crate::error::Result;
use crate::{ModelOptions, Outcome, Verdict};
use std::path::Path;

pub(super) fn answers_to_open_checks(worlds: &mut Worlds, path: &Path, seconds: u64, outcomes: &[Outcome]) -> Result<Vec<Outcome>> {
    let open: Vec<String> = outcomes.iter().filter(|outcome| is_open(outcome)).map(|outcome| outcome.check.clone()).collect();

    Deepening { worlds, first: 0, path, is_cut: false, seconds }.outcomes(|world| ModelOptions { only_checks: Some(open.clone()), ..world.clone() })
}

pub(super) fn improve(outcomes: &mut [Outcome], found: Vec<Outcome>) {
    for found in found.into_iter().filter(|found| is_found(found) || found.verdict == Verdict::Possible) {
        if let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == found.check && is_open(outcome)) {
            *outcome = found;
        }
    }
}

pub(super) fn is_open(outcome: &Outcome) -> bool {
    !is_found(outcome) && outcome.verdict != Verdict::Possible
}

fn is_found(outcome: &Outcome) -> bool {
    outcome.verdict == if looks_for_one_run(&outcome.check) { Verdict::Holds } else { Verdict::Violated }
}

fn looks_for_one_run(check: &str) -> bool {
    check == can_finish::NAME || check.starts_with(starts::PREFIX)
}
