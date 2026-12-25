use super::assumed::proven;
use super::assumptions::{is_assumed, named_assumptions};
use super::loops::Loops;
use super::open_end::open_end;
use super::outcome::{Outcome, Verdict};
use super::php_error;
use super::trace::Trace;
use crate::checks::{Check, Kind};
use crate::model::Model;
use crate::search::{Answer, Budget, Reason, Search, Time, Way};
use std::io::Result;
use std::path::Path;

const LOST_BY_THE_SDK: &str = "The cause is not in the workflow: its method ends, but the PHP SDK removes the completion when a cancellation request is in the same workflow task, and the run stays open.";

pub struct World<'a> {
    pub model: &'a Model,
    search: Search<'a>,
}

impl<'a> World<'a> {
    pub fn new(checker: &'a Path, folder: &Path, model: &'a Model, budget: Budget, time: &'a Time) -> Result<Self> {
        Ok(Self { model, search: Search::new(checker, folder, model, budget, time)? })
    }

    pub fn outcomes(&self) -> Result<Vec<Outcome>> {
        self.model.checks.iter().map(|check| self.outcome(check)).collect()
    }

    pub fn outcome(&self, check: &Check) -> Result<Outcome> {
        let (outcome, trace) = self.decided(check)?;
        let outcome = open_end(self, check, outcome)?;

        proven(self, check, php_error::explained(outcome, trace.as_ref()))
    }

    pub fn is_complete(&self) -> Result<bool> {
        self.search.is_complete()
    }

    pub fn answer(&self, check: &Check) -> Result<Answer> {
        self.search.answer(check)
    }

    pub fn answer_with_ways<'w>(&self, check: &Check, ways: impl Iterator<Item = &'w Way>) -> Result<Answer> {
        self.search.answer_with_ways(check, ways)
    }

    fn decided(&self, check: &Check) -> Result<(Outcome, Option<Trace>)> {
        if check.kind == Kind::Ends {
            return self.ends(check);
        }
        let (found, absent) = if check.kind == Kind::Reaches { (Verdict::Holds, Verdict::Violated) } else { (Verdict::Violated, Verdict::Holds) };
        let outcome = |verdict, reasons| Outcome::new(&check.name, verdict, reasons);
        let certain = check.without_assumptions();
        if self.search.finds(&certain)? {
            let trace = if check.kind == Kind::Reaches { None } else { self.trace(&certain)? };

            return Ok((outcome(found, vec![]), trace));
        }
        if self.search.finds(check)? {
            let trace = self.trace(check)?;

            return Ok((outcome(Verdict::Possible, named_assumptions(check, trace.as_ref())), trace));
        }

        Ok(match self.answer(check)? {
            Answer::Unknown(reason) => (outcome(Verdict::Undetermined, vec![unknown(&reason)]), None),
            Answer::Absent => (outcome(absent, vec![]), None),
            Answer::Found(report) => (outcome(found, vec![]), Some(Trace::of(&report))),
        })
    }

    fn ends(&self, check: &Check) -> Result<(Outcome, Option<Trace>)> {
        let outcome = |verdict, reasons| Outcome::new(&check.name, verdict, reasons);
        let mut loops = Loops::default();
        let trace = match loops.answer(self, check)? {
            Answer::Absent => return Ok((outcome(Verdict::Holds, loops.reason(self)), None)),
            Answer::Unknown(reason) => return Ok((loops.open(self, &check.name, &reason), None)),
            Answer::Found(report) => Trace::of(&report),
        };
        if !is_assumed(check, &trace) {
            return Ok((outcome(Verdict::Violated, self.lost_by_the_sdk(check, loops)?), Some(trace)));
        }
        let certain = check.without_assumptions();

        Ok(match loops.answer(self, &certain)? {
            Answer::Found(report) => (outcome(Verdict::Violated, self.lost_by_the_sdk(&certain, loops)?), Some(Trace::of(&report))),
            Answer::Absent | Answer::Unknown(_) => {
                let mut reasons = named_assumptions(check, Some(&trace));
                reasons.extend(self.lost_by_the_sdk(check, loops)?);

                (outcome(Verdict::Possible, reasons), Some(trace))
            }
        })
    }

    fn lost_by_the_sdk(&self, check: &Check, mut loops: Loops) -> Result<Vec<String>> {
        let Some(check) = check.unless_the_sdk_loses_the_completion() else { return Ok(vec![]) };
        let is_only_lost = loops.answer(self, &check)? == Answer::Absent;

        Ok(is_only_lost.then(|| LOST_BY_THE_SDK.into()).into_iter().collect())
    }

    fn trace(&self, check: &Check) -> Result<Option<Trace>> {
        Ok(traced(self.answer(check)?))
    }
}

fn traced(answer: Answer) -> Option<Trace> {
    match answer {
        Answer::Found(report) => Some(Trace::of(&report)),
        Answer::Absent | Answer::Unknown(_) => None,
    }
}

pub fn unknown(reason: &Reason) -> String {
    match reason {
        Reason::Bound(bounds) => format!("A bound stops a run: {}.", Vec::from_iter(bounds.iter().map(String::as_str)).join(", ")),
        Reason::States => "The search gets to the limit of states.".into(),
        Reason::Seconds => "The search gets to the limit of time.".into(),
        Reason::Class => "The class gets to its limit of time.".into(),
        Reason::Memory => "The search gets to the limit of memory.".into(),
        Reason::Error(message) => format!("The search stops with an error: {message}"),
    }
}
