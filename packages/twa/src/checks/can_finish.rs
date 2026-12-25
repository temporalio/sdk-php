use super::{Audited, StandardCheck};
use crate::audit::{Deepening, RUN_LIMITS_PER_CLASS, without};
use crate::children::spent;
use crate::error::Result;
use crate::open::Open;
use crate::options::Standard;
use crate::rules::{Check, Expression, FINISHED, Failure, Kind, Rule, Test};
use crate::{ModelOptions, Outcome, Verdict};
use std::time::Duration;

pub const NAME: &str = "StandardCanFinish";
const LAST_MESSAGES: usize = 8;
const MESSAGES: &str = "Messages";

pub const CHECK: StandardCheck = StandardCheck {
    name: NAME,
    assertion: Some("assertCanFinish"),
    checks: |_| {
        let test = Test::Exists { test: Expression::Finished, uncut: false };
        vec![Check::standard(NAME, format!("~({FINISHED})"), false, false, Failure::CanFinish, test)]
    },
    read,
    ..StandardCheck::PLAIN
};

fn read(audited: &mut Audited, outcome: &mut Outcome) -> Result<()> {
    let handlers = has_messages(audited.options) && !audited.never_finishes;
    let is_open = outcome.verdict == Verdict::Violated || needs_messages(outcome);
    if !is_open || !handlers && audited.left_out.is_empty() {
        return Ok(());
    }
    let (messages, finish) = if audited.never_finishes { (audited.options.max_messages, None) } else { more_messages(audited)? };
    if let Some(finish) = finish {
        *outcome = finish;
    } else {
        outcome.verdict = Verdict::Undetermined;
        let budget = if handlers { format!(" with maxMessages = {messages}") } else { String::new() };
        outcome.message = Some(format!("No run of the workflow finishes in the world of the audit{budget}.{}", without(audited.left_out)));
    }

    Ok(())
}

pub fn needs_messages(outcome: &Outcome) -> bool {
    outcome.open == Some(Open::Messages)
}

fn has_messages(world: &ModelOptions) -> bool {
    !world.signals.is_empty() || !world.updates.is_empty()
}

fn more_messages(audited: &mut Audited) -> Result<(usize, Option<Outcome>)> {
    let started = spent();
    let budget = Duration::from_secs(audited.seconds) * RUN_LIMITS_PER_CLASS;
    let path = audited.path.join(MESSAGES);
    let mut messages = audited.options.max_messages;
    let finish = Rule { given: None, kind: Kind::Reachable(Expression::Finished) };
    while has_messages(audited.options) && messages < LAST_MESSAGES && spent() - started < budget {
        let more = (messages * 2).min(LAST_MESSAGES);
        let outcomes =
            Deepening { worlds: &mut *audited.worlds, first: audited.first, path: &path, is_cut: false, seconds: audited.seconds }.outcomes(|world| {
                ModelOptions { standard: Standard::Switch(false), rules: [(NAME.to_string(), finish.clone())].into(), max_messages: more, ..world.clone() }
            })?;
        match outcomes.into_iter().next() {
            Some(outcome) if outcome.verdict == Verdict::Holds => return Ok((more, Some(outcome))),
            Some(outcome) if outcome.verdict == Verdict::Violated => messages = more,
            _ => break,
        }
    }

    Ok((messages, None))
}
