use super::{FIRST_BOUND, deepen};
use crate::checks::{can_finish, starts};
use crate::error::Result;
use crate::{Cases, ModelOptions, Outcome, Project, Verdict};
use std::path::PathBuf;

pub(super) struct SecondWorld<'a> {
    pub project: &'a Project,
    pub class: &'a str,
    pub path: PathBuf,
    pub is_cut: bool,
    pub seconds: u64,
}

impl SecondWorld<'_> {
    pub fn check(&self, world: &ModelOptions) -> Result<Vec<Outcome>> {
        if self.is_cut {
            return Cases::convert(self.project, self.class, &ModelOptions { max_operations: Some(FIRST_BOUND), ..world.clone() })?.check(&self.path);
        }

        Ok(deepen(self.project, self.class, &self.path, world, self.seconds)?.1)
    }
}

pub(super) fn improve(outcomes: &mut [Outcome], found: Vec<Outcome>) {
    for found in found.into_iter().filter(|found| is_found(found) || found.verdict == Verdict::Possible) {
        if let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == found.check && is_open(outcome)) {
            *outcome = found;
        }
    }
}

pub(super) fn is_found(outcome: &Outcome) -> bool {
    outcome.verdict == if looks_for_one_run(&outcome.check) { Verdict::Holds } else { Verdict::Violated }
}

fn is_open(outcome: &Outcome) -> bool {
    !is_found(outcome) && outcome.verdict != Verdict::Possible
}

fn looks_for_one_run(check: &str) -> bool {
    check == can_finish::NAME || check.starts_with(starts::PREFIX)
}
