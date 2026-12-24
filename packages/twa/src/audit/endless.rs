use super::cancelled::without_failures;
use super::{Verdict, deepen};
use crate::checks::{can_finish, finishes, finishes_after_cancel, never_stops};
use crate::error::Result;
use crate::{ModelOptions, Outcome, Project};
use std::path::Path;

const ENDLESS: &str = "Endless";
const ONLY_A_CANCELLATION: &str =
    "Only a cancellation request ends a run in which no operation fails. StandardFinishesAfterCancel tells whether each run ends after it.";

pub(super) fn ends_only_after_a_cancellation(
    project: &Project,
    class: &str,
    path: &Path,
    world: &ModelOptions,
    outcomes: &mut [Outcome],
    seconds: u64,
) -> Result<()> {
    let has = |check: &str, verdict: Verdict| outcomes.iter().any(|outcome| outcome.check == check && outcome.verdict == verdict);
    if !has(finishes::NAME, Verdict::Violated) || !has(finishes_after_cancel::NAME, Verdict::Holds) {
        return Ok(());
    }
    let path = path.join(ENDLESS);
    let is = |check: &str, verdict: Verdict, world: &ModelOptions| -> Result<bool> {
        let only = ModelOptions { only_checks: Some(vec![check.into()]), ..world.clone() };
        Ok(deepen(project, class, &path.join(check), &only, seconds)?.1.iter().all(|outcome| outcome.verdict == verdict))
    };
    if is(never_stops::NAME, Verdict::Holds, world)? && is(can_finish::NAME, Verdict::Violated, &without_failures(world))? {
        for outcome in
            outcomes.iter_mut().filter(|outcome| [finishes::NAME, can_finish::NAME].contains(&outcome.check.as_str()) && outcome.verdict != Verdict::Holds)
        {
            outcome.passed = true;
            outcome.verdict = Verdict::Holds;
            outcome.message = Some(ONLY_A_CANCELLATION.into());
            outcome.trace.clear();
            outcome.r#loop = None;
        }
    }

    Ok(())
}
