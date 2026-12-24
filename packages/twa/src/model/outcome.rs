use super::check::{Bounds, Certainty, Check};
use super::checker::model_message;
use super::host::host_state;
use super::limits::is_limit;
use super::loops::{cut_loops, looped};
use super::places::repeated_operations;
use super::steps::{Step, choices, steps};
use super::{BEFORE_THE_BOUND, Model, NO_PROGRESS, VIEW};
use crate::checks::{can_finish, cleanup_runs_after_cancel, finishes, no_php_error};
use crate::error::{Error, Result};
use crate::options::Engine;
use crate::rules::{self, Test, Verdict};
use crate::stopped_start::stopped_start;
use crate::value::parse_value;
use crate::{run, tla};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

const BEFORE_THE_LAST_MESSAGE: &str = "BeforeTheLastMessage";
const NO_ERROR_IS_ASSUMED: &str = "NoErrorIsAssumed";
const CERTAIN: &str = "Check_Without_A_Guess";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Outcome {
    pub rule: String,
    pub check: String,
    pub passed: bool,
    pub verdict: Verdict,
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreached: Option<Value>,
    pub trace: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#loop: Option<usize>,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<String>,
}

impl Model {
    pub(super) fn outcomes<'a>(&'a self, directory: &Path, mut answers: HashMap<&'a str, Rc<Value>>) -> Result<Vec<Outcome>> {
        let mut outcomes = vec![];
        let mut bounds = Bounds::default();
        let mut limit = answers.values().find(|report| is_limit(report)).cloned();
        for check in &self.checks {
            match self.outcome(directory, check, &mut answers, &mut limit, &mut bounds) {
                Err(Error::Check(message)) => {
                    outcomes.push(Outcome { verdict: Verdict::Error, assumptions: self.assumptions.clone(), ..undetermined(check, message) })
                }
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
                    Err(sampled) => return Ok(Outcome { assumptions: self.assumptions.clone(), ..undetermined(check, self.limit_message(&report, sampled)) }),
                }
            }
            false => report,
        };
        let cut = &mut bounds.operations;
        let (report, is_possible) = match self.certain(directory, check, &report, answers, cut)? {
            Certainty::Same => (report, false),
            Certainty::Of(certain) => (certain, false),
            Certainty::Guessed => (report, true),
        };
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
        let r#loop = report["loopTo"].as_i64().filter(|_| !trace.is_empty()).and_then(|start| match usize::try_from(start) {
            Ok(start) => start.checked_sub(1),
            Err(_) => trace.len().checked_sub(2),
        });
        let repeats = cut.as_ref().and_then(|cut| repeated_operations(cut, &self.positions)).filter(|_| self.endless);
        let looped = |message: String| looped(message, repeats.as_deref());
        let trace_steps = steps(trace, &self.positions, self.start_values.then_some(&self.arguments));
        let last = trace.last().map(|entry| parse_value(entry["state"]["state"].as_str().unwrap_or_default()));
        let rejected = last.as_ref().and_then(|state| self.cleanups.get(state["rejected"].as_str()?)).filter(|_| check.name == cleanup_runs_after_cancel::NAME);
        let failure = &rejected.map(|place| cleanup_runs_after_cancel::failure(&format!("the command at {place}")));
        let failure = failure.as_ref().unwrap_or(&check.failure);
        let message = match &*cut {
            _ if is_possible => Some(rules::possible(failure, check.holds, &check.name, &choices(&trace_steps))),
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
            _ => (!passed).then(|| failure.message(&check.rule, None)),
        };
        let (verdict, message) = match self.undecided(directory, check, verdict, bounds)? {
            None => (verdict, message),
            reason => (Verdict::Undetermined, reason),
        };
        let explained = check.test.as_ref().filter(|_| !passed);
        let values = match (explained, &last) {
            (Some(test), Some(state)) => run::values(test, &host_state(state, &self.shown, &self.positions), Some(&state["received"])),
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
            engine: Engine::Model,
            assumptions: self.assumptions.clone(),
        })
    }

    fn certain<'a>(
        &'a self,
        directory: &Path,
        check: &Check,
        report: &Value,
        answers: &mut HashMap<&'a str, Rc<Value>>,
        cut: &mut Option<Value>,
    ) -> Result<Certainty> {
        let last = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"]["state"].as_str());
        let (Some(formula), Some(last)) = (&check.without_a_guess, last) else { return Ok(Certainty::Same) };
        if holds(report, check)? || parse_value(last)["guessed"] != true {
            return Ok(Certainty::Same);
        }
        if check.name == can_finish::NAME && self.always_finishes(directory, answers)? && self.runs_to_the_end(directory, cut)? {
            return Ok(Certainty::Same);
        }
        let module = format!("{}_Certain", self.name);
        std::fs::write(directory.join(format!("{module}.tla")), format!("---- MODULE {module} ----\nEXTENDS {}\n{CERTAIN} == {formula}\n====\n", self.name))?;
        let lines = if check.temporal { format!("PROPERTY {CERTAIN}\n") } else { format!("INVARIANT {CERTAIN}\n{VIEW}") };
        let output = self.everystate(directory, CERTAIN, &lines, &module, &[])?;

        Ok(match self.report(&output, true) {
            Some(certain) if !is_limit(&certain) && holds(&certain, check).is_ok_and(|holds| !holds) => Certainty::Of(Rc::new(certain)),
            _ => Certainty::Guessed,
        })
    }

    fn undecided(&self, directory: &Path, check: &Check, verdict: Verdict, bounds: &mut Bounds) -> Result<Option<String>> {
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
            return Ok(self.stopped_by(report, |_| rules::unfinished(&check.failure, self.max_messages)));
        }
        if verdict == Verdict::Holds && check.name == no_php_error::NAME && self.is_unproven {
            let report = self.invariant(directory, &self.name, NO_ERROR_IS_ASSUMED, NO_ERROR_IS_ASSUMED)?;
            return Ok(self.stopped_by(&report, |state| rules::unproven(state["assumed"].as_str().unwrap_or_default())));
        }

        Ok(None)
    }

    fn stopped_by(&self, report: &Value, reason: impl Fn(&Value) -> String) -> Option<String> {
        if is_limit(report) {
            return Some(self.limit_message(report, None));
        }
        let last = report["trace"].as_array()?.last()?["state"]["state"].as_str()?;

        Some(reason(&parse_value(last)))
    }

    fn is_bounded(&self) -> bool {
        self.max_operations.is_some() || !self.bounded_loops.is_empty()
    }

    fn runs_to_the_end(&self, directory: &Path, cut: &mut Option<Value>) -> Result<bool> {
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

pub(super) fn undetermined(check: &Check, message: String) -> Outcome {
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
        engine: Engine::Model,
        assumptions: vec![],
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
    let (prefix, suffix) = (inner(&rules::unknown_value(&check.rule)), inner(rules::UNKNOWN_VALUE_ACTION));
    if let Some(start) = reason.find(&prefix)
        && let Some(length) = reason[start..].find(&suffix)
        && let Ok(message) = serde_json::from_str::<String>(&format!("\"{}\"", &reason[start..start + length + suffix.len()]))
    {
        return Error::Check(message);
    }
    Error::Check(format!("The check {} of the rule {} stops with an error: {}", check.name, check.rule, model_message(&reason.to_string())))
}
