use super::outcome::{Outcome, Verdict};
use super::trace::Trace;

const NO_ERROR: &str = "StandardNoPhpError";
const FINISHES: &str = "StandardFinishes";
const CAN_FINISH: &str = "StandardCanFinish";

pub fn explained(mut outcome: Outcome, trace: Option<&Trace>) -> Outcome {
    let is_stuck = |trace: &&Trace| trace.last("status").is_some_and(|status| status == "stuck");
    let trace = match &*outcome.check {
        NO_ERROR => trace,
        FINISHES => trace.filter(is_stuck),
        _ => None,
    };
    if let Some(error) = trace.and_then(|trace| trace.last("phpError")).filter(|error| error["class"].is_string()) {
        let text = |field: &str| error[field].as_str().map(String::from);
        let place = text("place").map_or_else(String::new, |place| format!(" at {place}"));
        let message = text("message").map_or_else(String::new, |message| format!(": {message}"));
        outcome.reasons.insert(0, format!("PHP raises {}{place}{message}", text("class").unwrap_or_default()));
    }

    outcome
}

pub fn explain_that_no_run_finishes(outcomes: &mut [Outcome]) {
    let of = |check: &str| outcomes.iter().find(|outcome| outcome.is(check, Verdict::Violated));
    let reasons = match (of(FINISHES), of(NO_ERROR)) {
        (Some(finishes), Some(error)) if finishes.reasons == error.reasons => error.reasons.clone(),
        _ => return,
    };
    if let Some(own) = outcomes.iter_mut().find(|outcome| outcome.is(CAN_FINISH, Verdict::Violated)) {
        own.reasons = reasons;
    }
}
