use super::check::{Bounds, Certainty, Check};
use super::checker::model_message;
use super::host::host_state;
use super::limits::is_limit;
use super::loops::{cut_loops, looped};
use super::places::repeated_operations;
use super::steps::{Step, choices, steps};
use super::{BEFORE_THE_BOUND, Model, NO_PROGRESS, VIEW};
use crate::checks::finishes_after_cancel::{self, LOSES_COMPLETION, LOST_BY_THE_SDK};
use crate::checks::{can_finish, cleanup_runs_after_cancel, finishes, no_php_error};
use crate::children::spent;
use crate::error::{Error, Result};
use crate::model::check::Cause;
use crate::model::check::FOR_EACH_ANSWER;
use crate::model::check::loop_start;
use crate::model::limits::open_after;
use crate::open::Open;
use crate::rules::message::DEPENDS_ON_NO_ANSWER;
use crate::rules::{self, Test, Verdict};
use crate::state::{self};
use crate::stopped_start::stopped_start;
use crate::tla;
use crate::value::parse_value;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::PoisonError;
use std::time::Duration;

const BEFORE_THE_LAST_MESSAGE: &str = "BeforeTheLastMessage";
const NO_ERROR_IS_ASSUMED: &str = "NoErrorIsAssumed";
const GAME_LIMIT: Duration = Duration::from_secs(3);
pub(super) const GAME_IS_OPEN: &str = "Game_IsOpen";

#[derive(Clone, Debug, Serialize)]
pub struct Outcome {
    pub rule: String,
    pub check: String,
    pub passed: bool,
    pub verdict: Verdict,
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreached: Option<Value>,
    pub trace: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#loop: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<String>,
    #[serde(rename = "libraryCalls", default, skip_serializing_if = "Vec::is_empty")]
    pub library_calls: Vec<LibraryCall>,
    #[serde(skip)]
    pub open: Option<Open>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LibraryCall {
    pub call: String,
    pub file: String,
    pub line: u32,
}

impl Model {
    pub(super) fn outcomes<'a>(&'a self, directory: &Path, mut answers: HashMap<&'a str, Rc<Value>>) -> Result<Vec<Outcome>> {
        let mut outcomes = vec![];
        let mut bounds = Bounds::default();
        let mut limit = answers.values().find(|report| is_limit(report)).cloned();
        for check in &self.checks {
            match self.outcome(directory, check, &mut answers, &mut limit, &mut bounds) {
                Err(Error::Check(message)) => outcomes.push(Outcome { verdict: Verdict::Error, ..self.undetermined(check, message, None) }),
                outcome => outcomes.push(outcome?),
            }
        }

        Ok(outcomes)
    }

    pub(super) fn outcome<'a>(
        &'a self,
        directory: &Path,
        check: &Check,
        answers: &mut HashMap<&'a str, Rc<Value>>,
        limit: &mut Option<Rc<Value>>,
        bounds: &mut Bounds,
    ) -> Result<Outcome> {
        let report = match (answers.remove(check.definition.as_str()), limit.as_ref()) {
            (Some(report), _) => report,
            (None, Some(report)) => report.clone(),
            (None, None) => Rc::new(self.run(directory, check, &[], check.holds || self.chooses)?),
        };
        let report = match is_limit(&report) {
            true => {
                *limit = Some(report.clone());
                match if check.temporal || self.without_sampling || report["status"] == NO_PROGRESS { Err(None) } else { self.sample(directory, check)? } {
                    Ok(sampled) => Rc::new(sampled),
                    Err(sampled) => return Ok(self.undetermined(check, self.limit_message(&report, sampled), Some(open_after(&report)))),
                }
            }
            false => report,
        };
        let cut = &mut bounds.operations;
        let certainty = self.certain(directory, check, &report, answers, cut)?;
        let is_possible = matches!(certainty, Certainty::Guessed);
        let depends_on_no_answer = matches!(certainty, Certainty::ForEachAnswer);
        let report = if let Certainty::Of(certain) = certainty { certain } else { report };
        let cause = if is_possible { Cause::Open } else { self.cause(directory, check, &report)? };
        let is_lost_by_the_sdk = matches!(cause, Cause::Sdk);
        let report = if let Cause::Workflow(other) = cause { other } else { report };
        let passed = holds(&report, check)? == check.holds;
        let bounded = passed == check.holds && self.is_bounded();
        if bounded {
            self.runs_to_the_end(directory, cut)?;
        }
        let verdict = match &*cut {
            _ if is_possible => Verdict::Possible,
            Some(bound) if bounded && bound["status"] != "ok" => Verdict::Undetermined,
            _ if passed => Verdict::Holds,
            _ => check.verdict,
        };
        let trace = match report["trace"].as_array() {
            Some(trace) if (!passed && check.holds) || (passed && self.minimum_versions) || is_possible => trace.as_slice(),
            _ => &[],
        };
        let r#loop = loop_start(&report, trace);
        let repeats = cut.as_ref().and_then(|cut| repeated_operations(cut, &self.positions)).filter(|_| self.endless);
        let looped = |message: String| looped(message, repeats.as_deref());
        let trace_steps = steps(trace, &self.positions, self.start_values.then_some(&self.arguments));
        let last = trace.last().map(|entry| parse_value(entry["state"]["state"].as_str().unwrap_or_default()));
        let rejected = self.rejected(check, last.as_ref());
        let failure = rejected.as_ref().unwrap_or(&check.failure);
        let open = match &*cut {
            Some(bound) if verdict == Verdict::Undetermined && is_limit(bound) => Some(open_after(bound)),
            Some(bound) if verdict == Verdict::Undetermined && !cut_loops(bound, "state").is_empty() => Some(Open::Loops),
            _ if verdict == Verdict::Undetermined => self.max_operations.map(|_| Open::Operations),
            _ => None,
        };
        let message = match &*cut {
            _ if is_possible => {
                let needs = last.as_ref().and_then(|last| self.needs(check, &trace_steps, last));
                Some(rules::possible(failure, check.holds, &check.name, &choices(&trace_steps), needs))
            }
            Some(bound) if verdict == Verdict::Undetermined && is_limit(bound) => Some(self.limit_message(bound, None)),
            Some(bound) if verdict == Verdict::Undetermined && !cut_loops(bound, "state").is_empty() => {
                let found = if passed { format!("The check {} found no violation.", check.name) } else { check.failure.message(&check.rule, None) };
                Some(format!("{found} {}", rules::stopped(&cut_loops(bound, "state"))))
            }
            Some(cut) if verdict == Verdict::Undetermined && passed => {
                let start = stopped_start(cut, &self.arguments).unwrap_or_default();
                self.max_operations.map(|bound| looped(rules::unviolated(&check.name, bound, &start)))
            }
            _ if verdict == Verdict::Undetermined => Some(looped(check.failure.message(&check.rule, self.max_operations))),
            _ if is_lost_by_the_sdk => Some(format!("{} {}", failure.message(&check.rule, None), LOST_BY_THE_SDK)),
            _ if !passed && depends_on_no_answer => Some(format!("{} {}", failure.message(&check.rule, None), DEPENDS_ON_NO_ANSWER)),
            _ => (!passed).then(|| failure.message(&check.rule, None)),
        };
        let (verdict, message, open) = match self.undecided(directory, check, verdict, bounds)? {
            None => (verdict, message, open),
            Some((reason, open)) => (Verdict::Undetermined, Some(reason), open),
        };
        let explained = check.test.as_ref().filter(|_| !passed);
        let values = match (explained, &last) {
            (Some(test), Some(state)) => state::values(test, &host_state(state, &self.shown, &self.positions), Some(&state["received"])),
            _ => vec![],
        };
        Ok(Outcome {
            rule: check.rule.clone(),
            check: check.name.clone(),
            passed: verdict == Verdict::Holds,
            verdict,
            message,
            values,
            unreached: explained.and_then(Test::unreached),
            trace: trace_steps,
            r#loop,
            assumptions: self.assumptions.clone(),
            library_calls: self.library_calls.clone(),
            open,
        })
    }

    pub(super) fn undetermined(&self, check: &Check, message: String, open: Option<Open>) -> Outcome {
        Outcome {
            rule: check.rule.clone(),
            check: check.name.clone(),
            passed: false,
            verdict: Verdict::Undetermined,
            message: Some(message),
            values: vec![],
            unreached: None,
            trace: vec![],
            r#loop: None,
            assumptions: self.assumptions.clone(),
            library_calls: self.library_calls.clone(),
            open,
        }
    }

    pub(super) fn rejected(&self, check: &Check, last: Option<&Value>) -> Option<rules::Failure> {
        let place = last.and_then(|state| self.cleanups.get(state["rejected"].as_str()?)).filter(|_| check.name == cleanup_runs_after_cancel::NAME);

        place.map(|place| cleanup_runs_after_cancel::failure(&format!("the command at {place}")))
    }

    pub(super) fn certain<'a>(
        &'a self,
        directory: &Path,
        check: &Check,
        report: &Value,
        answers: &mut HashMap<&'a str, Rc<Value>>,
        cut: &mut Option<Value>,
    ) -> Result<Certainty> {
        let last = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"]["state"].as_str());
        let Some(last) = last.map(parse_value) else { return Ok(Certainty::Same) };
        let needs = || self.needs(check, &steps(report["trace"].as_array().map_or(&[], Vec::as_slice), &self.positions, None), &last);
        if holds(report, check)? || last["guessed"] != true && (self.merged || needs().is_none()) {
            return Ok(Certainty::Same);
        }
        if !self.merged && check.name == can_finish::NAME && self.always_finishes(directory, answers)? && self.runs_to_the_end(directory, cut)? {
            return Ok(Certainty::Same);
        }
        if !self.merged && report[FOR_EACH_ANSWER].as_bool().unwrap_or_else(|| self.breaks_for_each_answer(directory, check)) {
            return Ok(Certainty::ForEachAnswer);
        }
        let formula = match &check.without_a_guess {
            Some(formula) => formula,
            None if self.chooses => return Ok(Certainty::Guessed),
            None => &check.definition,
        };
        Ok(match self.variant(directory, "Certain", check, formula)? {
            Some(certain) if !is_limit(&certain) && holds(&certain, check).is_ok_and(|holds| !holds) => Certainty::Of(Rc::new(certain)),
            _ => Certainty::Guessed,
        })
    }

    pub(super) fn cause(&self, directory: &Path, check: &Check, report: &Value) -> Result<Cause> {
        if check.name != finishes_after_cancel::NAME || is_limit(report) || holds(report, check)? {
            return Ok(Cause::Open);
        }
        let formula = format!("{} \\/ {}", LOSES_COMPLETION, check.without_a_guess.as_ref().unwrap_or(&check.definition));

        Ok(match self.variant(directory, "Cause", check, &formula)? {
            Some(other) if !is_limit(&other) => match holds(&other, check) {
                Ok(true) => Cause::Sdk,
                Ok(false) => Cause::Workflow(Rc::new(other)),
                Err(_) => Cause::Open,
            },
            _ => Cause::Open,
        })
    }

    fn variant(&self, directory: &Path, name: &str, check: &Check, formula: &str) -> Result<Option<Value>> {
        let module = format!("{}_{name}", self.name);
        let definition = format!("Check_{name}");
        std::fs::write(directory.join(format!("{module}.tla")), self.without_assumed_failures(check, &module, &definition, formula))?;
        let lines = if check.temporal { format!("PROPERTY {definition}\n") } else { format!("INVARIANT {definition}\n{VIEW}") };
        let output = self.everystate(directory, &definition, &lines, &module, &[])?;

        Ok(self.report(&output, true))
    }

    fn without_assumed_failures(&self, check: &Check, module: &str, name: &str, formula: &str) -> String {
        match self.assumed_failures.as_ref().filter(|_| check.holds && !self.merged) {
            Some(assumed) => self.with_definition(&assumed.certain(&self.module), module, name, formula),
            None => format!("---- MODULE {module} ----\nEXTENDS {}\n{name} == {formula}\n====\n", self.name),
        }
    }

    pub(super) fn needs(&self, check: &Check, steps: &[Step], last: &Value) -> Option<String> {
        self.assumed_failures.as_ref().filter(|_| check.holds)?.needs(steps, last)
    }

    pub(super) fn breaks_for_each_answer(&self, directory: &Path, check: &Check) -> bool {
        let Some(broken) = &check.broken else { return false };
        let module = format!("{}_Game", self.name);
        let text = self.without_assumed_failures(check, &module, "Game_Broken", &format!("{broken}\n\n{}", self.game));
        let deadline = *self.deadline.lock().unwrap_or_else(PoisonError::into_inner);
        let limit = spent() + GAME_LIMIT;
        self.set_deadline(Some(deadline.map_or(limit, |deadline| deadline.min(limit))));
        let output = std::fs::write(directory.join(format!("{module}.tla")), text)
            .and_then(|()| self.everystate(directory, GAME_IS_OPEN, &format!("INVARIANT {GAME_IS_OPEN}\nVIEW Game_State\n"), &module, &[]));
        self.set_deadline(deadline);

        output.ok().and_then(|output| self.report(&output, false)).is_some_and(|report| report["status"] == "invariant")
    }

    pub(super) fn undecided(&self, directory: &Path, check: &Check, verdict: Verdict, bounds: &mut Bounds) -> Result<Option<(String, Option<Open>)>> {
        let is_open_end = match verdict {
            Verdict::Holds => check.test == Some(Test::Finishes),
            Verdict::Violated => matches!(check.failure, rules::Failure::CanFinish),
            _ => false,
        };
        if is_open_end && !self.never_waits {
            let report = match bounds.messages.take() {
                Some(report) => report,
                None => self.invariant(directory, &self.name, BEFORE_THE_LAST_MESSAGE, BEFORE_THE_LAST_MESSAGE)?,
            };
            let report = bounds.messages.insert(report);
            let open = self.stopped_by(report, rules::unfinished(&check.failure, self.max_messages), Some(Open::Messages));
            return match self.each_message {
                Some(messages) if open.is_some() && check.temporal && self.finishes_after_each_message(directory, messages)? => Ok(None),
                _ => Ok(open),
            };
        }
        if verdict == Verdict::Holds && check.name == no_php_error::NAME && !self.unproven.is_empty() {
            let report = self.invariant(directory, &self.name, NO_ERROR_IS_ASSUMED, NO_ERROR_IS_ASSUMED)?;
            return Ok(self.stopped_by(&report, rules::unproven(&self.unproven), None));
        }

        Ok(None)
    }

    fn stopped_by(&self, report: &Value, reason: String, open: Option<Open>) -> Option<(String, Option<Open>)> {
        if is_limit(report) {
            return Some((self.limit_message(report, None), Some(open_after(report))));
        }
        report["trace"].as_array()?.last()?;

        Some((reason, open))
    }

    fn is_bounded(&self) -> bool {
        self.max_operations.is_some() || !self.bounded_loops.is_empty()
    }

    pub(super) fn runs_to_the_end(&self, directory: &Path, cut: &mut Option<Value>) -> Result<bool> {
        if self.is_bounded() && cut.is_none() {
            *cut = Some(self.invariant(directory, &self.name, BEFORE_THE_BOUND, BEFORE_THE_BOUND)?);
        }

        Ok(cut.as_ref().is_none_or(|bound| bound["status"] == "ok"))
    }

    fn always_finishes<'a>(&'a self, directory: &Path, answers: &mut HashMap<&'a str, Rc<Value>>) -> Result<bool> {
        let Some(finishes) = self.checks.iter().find(|check| check.name == finishes::NAME && self.never_waits) else {
            return Ok(false);
        };
        let Ok(report) = self.run(directory, finishes, &[], true).map(Rc::new) else { return Ok(false) };
        answers.insert(&finishes.definition, report.clone());

        Ok(!is_limit(&report) && holds(&report, finishes)?)
    }
}

pub(super) fn holds(report: &Value, check: &Check) -> Result<bool> {
    let status = report["status"].as_str().unwrap_or_default();
    match status {
        "ok" => Ok(true),
        "invariant" | "invariant-init" | "action-property" | "liveness" | "implied-init" => Ok(false),
        _ => Err(stopped(check, report["message"].as_str().map_or_else(|| format!("the model checker gives the status {status}"), String::from))),
    }
}

pub(super) fn stopped(check: &Check, reason: impl std::fmt::Display) -> Error {
    let reason = reason.to_string();
    let inner = |text: &str| {
        let quoted = tla::string(text);
        quoted[1..quoted.len() - 1].to_string()
    };
    if let Some(start) = reason.find(&inner(&rules::unknown_value(&check.rule)))
        && let Some(Ok(message)) = serde_json::Deserializer::from_str(&format!("\"{}", &reason[start..])).into_iter::<String>().next()
    {
        return Error::Check(message);
    }
    Error::Check(format!("The check {} of the rule {} stops with an error: {}", check.name, check.rule, model_message(&reason.to_string())))
}
