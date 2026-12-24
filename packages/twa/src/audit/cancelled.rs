use super::{FIRST_BOUND, Verdict, deepen};
use crate::error::Result;
use crate::model::STARTS;
use crate::rules::{CLEANUP_RUNS_AFTER_CANCEL, FINISHES_AFTER_CANCEL};
use crate::{Cases, ModelOptions, Outcome, Project};
use std::path::{Path, PathBuf};

const WITH_FAILURES: &str = "WithFailures";

pub(super) fn without_failures(world: &ModelOptions) -> ModelOptions {
    let mut quiet = world.clone();
    quiet.failures.retain(|name, _| quiet.results.get(name).is_some_and(Vec::is_empty));
    quiet
}

pub(super) struct SecondWorld<'a> {
    pub project: &'a Project,
    pub class: &'a str,
    pub path: PathBuf,
    pub world: &'a ModelOptions,
    pub is_cut: bool,
    pub seconds: u64,
}

impl SecondWorld<'_> {
    pub fn after_cancel(&self) -> Result<Vec<Outcome>> {
        self.check(&self.path, without_failures(self.world), vec![FINISHES_AFTER_CANCEL.into(), CLEANUP_RUNS_AFTER_CANCEL.into()])
    }

    pub fn add_starts(&self, outcomes: &mut [Outcome]) -> Result<()> {
        let missing = outcomes.iter().filter(|outcome| outcome.check.starts_with(STARTS) && outcome.verdict != Verdict::Holds);
        let missing: Vec<String> = missing.map(|outcome| outcome.check.clone()).collect();
        if missing.is_empty() {
            return Ok(());
        }
        for found in self.check(&self.path.join(WITH_FAILURES), self.world.clone(), missing)? {
            if let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == found.check)
                && (found.verdict == Verdict::Holds || outcome.verdict == Verdict::Violated)
            {
                *outcome = found;
            }
        }

        Ok(())
    }

    fn check(&self, path: &Path, world: ModelOptions, checks: Vec<String>) -> Result<Vec<Outcome>> {
        let cancelled = ModelOptions { cancellable: true, only_checks: Some(checks), ..world };
        if self.is_cut {
            return Cases::convert(self.project, self.class, &ModelOptions { max_operations: Some(FIRST_BOUND), ..cancelled })?.check(path);
        }

        Ok(deepen(self.project, self.class, path, &cancelled, self.seconds)?.1)
    }
}
