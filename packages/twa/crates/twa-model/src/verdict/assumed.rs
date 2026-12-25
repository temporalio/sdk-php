use super::assumptions::made_up;
use super::decide::{World, unknown};
use super::outcome::{Outcome, Verdict};
use super::trace::Trace;
use crate::checks::{Check, Kind, MADE_UP, condition};
use crate::search::Answer;
use std::io::Result;

const SOME_VALUES: &str = "No run of the model gets to the state that the check looks for. The model has only some values of the data:";
const UNREACHED: &str = "No run of the model gets to the state that the check looks for. This is certain only if";
const UNPROVEN: &str = "No run of the model breaks the check. The check holds if";

pub fn proven(world: &World, check: &Check, outcome: Outcome) -> Result<Outcome> {
    let (absent, unproven) = if check.kind == Kind::Reaches { (Verdict::Violated, UNREACHED) } else { (Verdict::Holds, UNPROVEN) };
    if outcome.verdict != absent {
        return Ok(outcome);
    }
    for (kind, condition) in check.needs() {
        let reason = match world.answer(&condition)? {
            Answer::Absent => continue,
            Answer::Found(report) => {
                let assumed = Trace::of(&report).last("assumed").and_then(|assumed| assumed[kind].as_str().map(String::from));

                format!("{unproven} {}.", assumed.unwrap_or_default())
            }
            Answer::Unknown(reason) => unknown(&reason),
        };

        return Ok(Outcome { verdict: Verdict::Undetermined, reasons: vec![reason], ..outcome });
    }
    if check.kind == Kind::Reaches {
        return needs_no_made_up_data(world, outcome);
    }

    Ok(outcome)
}

fn needs_no_made_up_data(world: &World, outcome: Outcome) -> Result<Outcome> {
    let reason = match world.answer(&condition(MADE_UP))? {
        Answer::Absent => return Ok(outcome),
        Answer::Found(report) => format!("{SOME_VALUES} {}.", Vec::from_iter(made_up(&Trace::of(&report))).join(" and ")),
        Answer::Unknown(reason) => unknown(&reason),
    };

    Ok(Outcome { verdict: Verdict::Undetermined, reasons: vec![reason], ..outcome })
}
