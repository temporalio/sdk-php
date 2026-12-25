use super::Worlds;
use super::outcome::{Outcome, Verdict};
use crate::checks::never_stops;
use crate::model::Model;
use std::io::Result;

const FINISHES: &str = "StandardFinishes";
const CAN_FINISH: &str = "StandardCanFinish";
const AFTER_CANCEL: &str = "StandardFinishesAfterCancel";
const REASON: &str = "Only a cancellation request ends a run in which no operation fails.";

pub fn ends_only_after_a_cancellation(worlds: &Worlds, model: &Model, outcomes: &mut [Outcome]) -> Result<()> {
    let has = |check, verdict| outcomes.iter().any(|outcome| outcome.is(check, verdict));
    if !has(FINISHES, Verdict::Violated) || !has(AFTER_CANCEL, Verdict::Holds) {
        return Ok(());
    }
    let is =
        |name: &str, model: &Model, verdict| -> Result<bool> { Ok(worlds.world(name, model)?.outcomes()?.iter().all(|outcome| outcome.verdict == verdict)) };
    let finish: Vec<_> = model.checks.iter().filter(|check| check.name == CAN_FINISH).cloned().collect();
    if is("never-stops", &model.with_checks(vec![never_stops()]), Verdict::Holds)?
        && is("without-failures", &model.without_failures(finish), Verdict::Violated)?
    {
        for outcome in outcomes.iter_mut().filter(|outcome| [FINISHES, CAN_FINISH].contains(&&*outcome.check) && outcome.verdict != Verdict::Holds) {
            *outcome = Outcome::new(&outcome.check, Verdict::Holds, vec![REASON.into()]);
        }
    }

    Ok(())
}
