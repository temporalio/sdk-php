use super::Verdict;
use super::second::SecondWorld;
use crate::checks::{cleanup_runs_after_cancel, finishes_after_cancel, starts};
use crate::error::Result;
use crate::{ModelOptions, Outcome};

const WITH_FAILURES: &str = "WithFailures";

pub(super) fn without_failures(world: &ModelOptions) -> ModelOptions {
    let mut quiet = world.clone();
    quiet.failures.retain(|name, _| quiet.results.get(name).is_some_and(Vec::is_empty));
    quiet
}

impl SecondWorld<'_> {
    pub fn after_cancel(&self, world: &ModelOptions) -> Result<Vec<Outcome>> {
        self.check(&with_cancellation(without_failures(world), vec![finishes_after_cancel::NAME.into(), cleanup_runs_after_cancel::NAME.into()]))
    }

    pub fn add_starts(&self, world: &ModelOptions, outcomes: &mut [Outcome]) -> Result<()> {
        let missing = outcomes.iter().filter(|outcome| outcome.check.starts_with(starts::PREFIX) && outcome.verdict != Verdict::Holds);
        let missing: Vec<String> = missing.map(|outcome| outcome.check.clone()).collect();
        if missing.is_empty() {
            return Ok(());
        }
        let with_failures = SecondWorld { path: self.path.join(WITH_FAILURES), ..*self };
        for found in with_failures.check(&with_cancellation(world.clone(), missing))? {
            if let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == found.check)
                && (found.verdict == Verdict::Holds || outcome.verdict == Verdict::Violated)
            {
                *outcome = found;
            }
        }

        Ok(())
    }
}

fn with_cancellation(world: ModelOptions, checks: Vec<String>) -> ModelOptions {
    ModelOptions { cancellable: true, only_checks: Some(checks), ..world }
}
