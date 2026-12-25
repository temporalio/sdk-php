use super::Verdict;
use super::cancelled::without_failures;
use super::deepen::{Deepening, bounds};
use super::worlds::Worlds;
use crate::checks::{can_finish, finishes, finishes_after_cancel, never_stops};
use crate::error::Result;
use crate::{ModelOptions, Outcome};
use std::path::Path;

type Change = fn(&ModelOptions) -> ModelOptions;

const ENDLESS: &str = "Endless";
const ONLY_A_CANCELLATION: &str =
    "Only a cancellation request ends a run in which no operation fails. StandardFinishesAfterCancel tells whether each run ends after it.";

pub(super) fn ends_only_after_a_cancellation(worlds: &mut Worlds, first: usize, path: &Path, outcomes: &mut [Outcome], seconds: u64) -> Result<()> {
    let has = |check: &str, verdict: Verdict| outcomes.iter().any(|outcome| outcome.check == check && outcome.verdict == verdict);
    if !has(finishes::NAME, Verdict::Violated) || !has(finishes_after_cancel::NAME, Verdict::Holds) {
        return Ok(());
    }
    let path = path.join(ENDLESS);
    let mut message = vec![ONLY_A_CANCELLATION.to_string()];
    let searches: [(_, _, Change); 2] = [(never_stops::NAME, Verdict::Holds, ModelOptions::clone), (can_finish::NAME, Verdict::Violated, without_failures)];
    for (check, verdict, world) in searches {
        let climbed = Deepening { worlds: &mut *worlds, first, path: &path.join(check), is_cut: false, seconds }
            .climb(|options| ModelOptions { only_checks: Some(vec![check.into()]), ..world(options) })?;
        for claim in climbed.claims {
            if claim.outcome.verdict != verdict {
                return Ok(());
            }
            message.extend(bounds(&claim, first, worlds).filter(|bounds| !message.contains(bounds)));
        }
    }
    for outcome in
        outcomes.iter_mut().filter(|outcome| [finishes::NAME, can_finish::NAME].contains(&outcome.check.as_str()) && outcome.verdict != Verdict::Holds)
    {
        outcome.passed = true;
        outcome.verdict = Verdict::Holds;
        outcome.message = Some(message.join(" "));
        outcome.trace.clear();
        outcome.r#loop = None;
    }

    Ok(())
}
