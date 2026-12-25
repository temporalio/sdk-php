use super::Verdict;
use super::deepen::Deepening;
use super::worlds::Worlds;
use crate::checks::{cleanup_runs_after_cancel, finishes_after_cancel, starts};
use crate::error::Result;
use crate::{ModelOptions, Outcome};
use std::path::{Path, PathBuf};

const WITH_FAILURES: &str = "WithFailures";

pub(super) fn without_failures(world: &ModelOptions) -> ModelOptions {
    let mut quiet = world.clone();
    quiet.failures.retain(|name, _| quiet.results.get(name).is_some_and(Vec::is_empty));
    quiet
}

pub(super) struct SecondWorld<'a, 'b> {
    pub worlds: &'a mut Worlds<'b>,
    pub first: usize,
    pub path: PathBuf,
    pub is_cut: bool,
    pub seconds: u64,
}

impl SecondWorld<'_, '_> {
    pub fn after_cancel(&mut self) -> Result<Vec<Outcome>> {
        let path = self.path.clone();
        self.check(&path, without_failures, vec![finishes_after_cancel::NAME.into(), cleanup_runs_after_cancel::NAME.into()])
    }

    pub fn add_starts(&mut self, outcomes: &mut [Outcome]) -> Result<()> {
        let missing = outcomes.iter().filter(|outcome| outcome.check.starts_with(starts::PREFIX) && outcome.verdict != Verdict::Holds);
        let missing: Vec<String> = missing.map(|outcome| outcome.check.clone()).collect();
        if missing.is_empty() {
            return Ok(());
        }
        for found in self.check(&self.path.join(WITH_FAILURES), ModelOptions::clone, missing)? {
            if let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == found.check)
                && (found.verdict == Verdict::Holds || outcome.verdict == Verdict::Violated)
            {
                *outcome = found;
            }
        }

        Ok(())
    }

    fn check(&mut self, path: &Path, world: fn(&ModelOptions) -> ModelOptions, checks: Vec<String>) -> Result<Vec<Outcome>> {
        Deepening { worlds: &mut *self.worlds, first: self.first, path, is_cut: self.is_cut, seconds: self.seconds }.outcomes(|options| ModelOptions {
            cancellable: true,
            only_checks: Some(checks.clone()),
            ..world(options)
        })
    }
}
