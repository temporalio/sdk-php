use super::{Audited, StandardCheck};
use crate::audit::{RUN_LIMITS_PER_CLASS, deepen, without};
use crate::children::spent;
use crate::error::Result;
use crate::options::Standard;
use crate::rules::{Check, Expression, FINISHED, Failure, Kind, MESSAGES_ADVICE, Rule, Test};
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

fn read(audited: &Audited, outcome: &mut Outcome) -> Result<()> {
    let handlers = has_messages(audited.options);
    let is_open = outcome.verdict == Verdict::Violated || needs_messages(outcome);
    if !is_open || !handlers && audited.left_out.is_empty() {
        return Ok(());
    }
    let (messages, finish) = more_messages(audited)?;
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
    outcome.message.as_ref().is_some_and(|message| message.ends_with(MESSAGES_ADVICE))
}

fn has_messages(world: &ModelOptions) -> bool {
    !world.signals.is_empty() || !world.updates.is_empty()
}

fn more_messages(audited: &Audited) -> Result<(usize, Option<Outcome>)> {
    let started = spent();
    let budget = Duration::from_secs(audited.seconds) * RUN_LIMITS_PER_CLASS;
    let world = audited.options;
    let mut messages = world.max_messages;
    let finish = Rule { given: None, kind: Kind::Reachable(Expression::Finished) };
    let only_finish = ModelOptions { standard: Standard::Switch(false), rules: [(NAME.to_string(), finish)].into(), ..world.clone() };
    while has_messages(world) && messages < LAST_MESSAGES && spent() - started < budget {
        let more = (messages * 2).min(LAST_MESSAGES);
        let options = ModelOptions { max_messages: more, ..only_finish.clone() };
        let (_, outcomes) = deepen(audited.project, audited.class, &audited.path.join(MESSAGES), &options, audited.seconds)?;
        match outcomes.into_iter().next() {
            Some(outcome) if outcome.verdict == Verdict::Holds => return Ok((more, Some(outcome))),
            Some(outcome) if outcome.verdict == Verdict::Violated => messages = more,
            _ => break,
        }
    }

    Ok((messages, None))
}
