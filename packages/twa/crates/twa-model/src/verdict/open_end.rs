use super::decide::{World, unknown};
use super::outcome::{Outcome, Verdict};
use crate::checks::{BEFORE_THE_LAST_MESSAGE, Check, Kind, condition};
use crate::search::Answer;
use std::io::Result;

pub const OPEN: &str = "A run waits for a message after the last message of the world.";
const FINISHED: [(&str, Verdict); 2] = [("StandardFinishes", Verdict::Holds), ("StandardCanFinish", Verdict::Violated)];

pub fn open_end(world: &World, check: &Check, outcome: Outcome) -> Result<Outcome> {
    if !FINISHED.contains(&(&*check.name, outcome.verdict)) {
        return Ok(outcome);
    }
    let reason = match world.answer(&condition(BEFORE_THE_LAST_MESSAGE))? {
        Answer::Absent => return Ok(outcome),
        Answer::Unknown(crate::search::Reason::Bound(_)) if check.kind == Kind::Reaches => return Ok(outcome),
        Answer::Found(_) => OPEN.into(),
        Answer::Unknown(reason) => unknown(&reason),
    };

    Ok(Outcome { verdict: Verdict::Undetermined, reasons: vec![reason], ..outcome })
}
