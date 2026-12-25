use super::limits::is_limit;
use super::outcome::Outcome;
use super::translate::max_messages;
use super::{Model, NO_PROGRESS, TIME_LIMIT, VIEW};
use crate::checks::can_finish;
use crate::checks::finishes;
use crate::children::spent;
use crate::error::Result;
use crate::model::files::is_guessed;
use crate::model::merged;
use crate::open::Open;
use crate::rules::{self, Test, Verdict};
use crate::tla;
use crate::value::parse_value;
use indexmap::IndexSet;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::PoisonError;
use std::time::Duration;

const HOLDING: &str = "checks-that-hold";
const COVER: &str = "Started_Cover";
const INITIAL_STATE: &str = "\n    /\\ state = ";
const END: &str = "\n\n====\n";
const ARRIVED: &str = "Each_Message_Arrived";
pub(super) const FOR_EACH_ANSWER: &str = "forEachAnswer";

pub(super) struct Check {
    pub(super) rule: String,
    pub(super) name: String,
    pub(super) definition: String,
    pub(super) temporal: bool,
    pub(super) holds: bool,
    pub(super) failure: rules::Failure,
    pub(super) verdict: Verdict,
    pub(super) started: Option<String>,
    pub(super) test: Option<Test>,
    pub(super) broken: Option<String>,
    pub(super) without_a_guess: Option<String>,
}

#[derive(Default)]
pub(super) struct Bounds {
    pub(super) operations: Option<Value>,
    pub(super) messages: Option<Value>,
}

pub(super) enum Cause {
    Open,
    Workflow(Rc<Value>),
    Sdk,
}

pub(super) enum Certainty {
    Same,
    Of(Rc<Value>),
    ForEachAnswer,
    Guessed,
}

#[derive(Serialize)]
pub struct Classed<'a, T> {
    pub class: &'a str,
    #[serde(flatten)]
    pub outcome: T,
}

impl Model {
    pub fn check(&self, directory: &Path) -> Result<Vec<Outcome>> {
        self.check_until(directory, self.deadline())
    }

    pub(super) fn finishes_after_each_message(&self, directory: &Path, messages: usize) -> Result<bool> {
        let module = format!("{}_{ARRIVED}", self.name);
        let text = self.module.replacen(&max_messages(self.max_messages), &max_messages(messages), 1).replacen(
            INITIAL_STATE,
            &format!("{INITIAL_STATE}[arrived |-> {{}}] @@ "),
            1,
        );
        let text = self.with_definition(&text, &module, ARRIVED, &finishes::after_each_message());
        std::fs::write(directory.join(format!("{module}.tla")), text)?;
        let output = self.everystate(directory, ARRIVED, &format!("PROPERTY {ARRIVED}\n"), &module, &[])?;

        Ok(self.report(&output, true).is_some_and(|report| report["status"] == "ok"))
    }

    pub(super) fn with_definition(&self, text: &str, module: &str, name: &str, formula: &str) -> String {
        text.replacen(&format!("---- MODULE {} ----", self.name), &format!("---- MODULE {module} ----"), 1).replacen(
            END,
            &format!("\n{name} == {formula}{END}"),
            1,
        )
    }

    pub(super) fn deadline(&self) -> Option<Duration> {
        self.seconds.map(|seconds| spent() + Duration::from_secs(seconds))
    }

    pub(crate) fn start_deadline(&self) {
        self.set_deadline(if self.late { Some(spent()) } else { self.deadline() });
    }

    pub(super) fn set_deadline(&self, deadline: Option<Duration>) {
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner) = deadline;
    }

    pub(super) fn check_until(&self, directory: &Path, deadline: Option<Duration>) -> Result<Vec<Outcome>> {
        self.set_deadline(deadline);
        if self.late {
            let message = self.limit_message(&json!({ "status": TIME_LIMIT }), None);
            return Ok(self.checks.iter().map(|check| self.undetermined(check, message.clone(), Some(Open::Limit))).collect());
        }
        self.save(directory)?;
        let mut answers =
            self.holding(directory, self.checks.iter().filter(|check| (check.holds || check.name == can_finish::NAME) && !check.temporal).collect());
        let finite = answers.values().any(|report| report["status"] == "ok");
        if !self.chooses && !answers.values().any(|report| is_limit(report)) {
            answers.extend(self.started(
                directory,
                finite,
                self.checks.iter().filter_map(|check| check.started.as_deref().map(|name| (check, name))).collect(),
            ));
        }

        self.outcomes(directory, answers)
    }

    pub(super) fn started<'a>(&self, directory: &Path, finite: bool, checks: Vec<(&'a Check, &'a str)>) -> HashMap<&'a str, Rc<Value>> {
        let mut answers = HashMap::new();
        let mut names: IndexSet<&str> = checks.iter().map(|(_, name)| *name).collect();
        let mut threshold = if finite { names.len().div_ceil(2) } else { 1 };
        let module = format!("{}_Cover", self.name);
        while names.len() > 1 {
            let set = tla::set(names.iter().map(|name| tla::string(name)));
            let cover = format!(
                "---- MODULE {module} ----\nEXTENDS {}\n{COVER} == Cardinality({{name \\in {set} : \\E id \\in DOMAIN state.operations : state.operations[id].name = name}}) < {threshold}\n====\n",
                self.name
            );
            let Some(report) = std::fs::write(directory.join(format!("{module}.tla")), cover)
                .and_then(|_| self.everystate(directory, COVER, &format!("INVARIANT {COVER}\n{VIEW}"), &module, &[]))
                .ok()
                .and_then(|output| self.report(&output, false))
            else {
                break;
            };
            let found: Vec<&str> = match report["status"].as_str() {
                Some("ok") if threshold == 1 => names.iter().copied().collect(),
                Some("ok") => {
                    threshold = threshold.div_ceil(2);
                    continue;
                }
                _ if is_limit(&report) => {
                    let report = Rc::new(json!({ "status": report["status"] }));
                    answers.extend(checks.iter().filter(|(_, name)| names.contains(name)).map(|(check, _)| (check.definition.as_str(), Rc::clone(&report))));
                    break;
                }
                Some("invariant") if report["name"] == COVER => {
                    let operations = last_operations(&report);
                    names.iter().copied().filter(|name| operations.iter().any(|operation| operation == name)).collect()
                }
                _ => break,
            };
            if found.is_empty() {
                break;
            }
            let report = Rc::new(json!({ "status": report["status"] }));
            answers.extend(checks.iter().filter(|(_, name)| found.contains(name)).map(|(check, _)| (check.definition.as_str(), Rc::clone(&report))));
            names.retain(|name| !found.contains(name));
            threshold = threshold.min(names.len().div_ceil(2));
        }

        answers
    }

    pub(super) fn holding<'a>(&self, directory: &Path, mut checks: Vec<&'a Check>) -> HashMap<&'a str, Rc<Value>> {
        let mut answers = HashMap::new();
        while checks.len() > 1 {
            let lines: String = checks.iter().map(|check| format!("INVARIANT {}\n", check.definition)).chain([VIEW.into()]).collect();
            let mut report =
                self.everystate(directory, HOLDING, &lines, &self.name, &[]).ok().and_then(|output| self.report(&output, true)).unwrap_or_default();
            if ["ok", TIME_LIMIT, NO_PROGRESS, merged::OPEN].iter().any(|status| report["status"] == *status) {
                let report = Rc::new(report);
                answers.extend(checks.into_iter().map(|check| (check.definition.as_str(), Rc::clone(&report))));
                return answers;
            }
            let violated = matches!(report["status"].as_str(), Some("invariant" | "invariant-init"));
            let Some(position) = checks.iter().position(|check| violated && report["name"] == check.definition.as_str()) else {
                break;
            };
            let check = checks.remove(position);
            if !self.merged && is_guessed(&report) {
                report[FOR_EACH_ANSWER] = json!(self.breaks_for_each_answer(directory, check));
            }
            answers.insert(check.definition.as_str(), Rc::new(report));
        }

        answers
    }
}

fn last_operations(report: &Value) -> Vec<String> {
    let state = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"]["state"].as_str()).map_or(Value::Null, parse_value);
    let operations: Vec<&Value> = match &state["operations"] {
        Value::Array(items) => items.iter().collect(),
        Value::Object(fields) => fields.values().collect(),
        _ => vec![],
    };

    operations.into_iter().filter_map(|operation| operation["name"].as_str().map(String::from)).collect()
}

pub(super) fn loop_start(report: &Value, trace: &[Value]) -> Option<usize> {
    report["loopTo"].as_i64().filter(|_| !trace.is_empty()).and_then(|start| match usize::try_from(start) {
        Ok(start) => start.checked_sub(1),
        Err(_) => trace.len().checked_sub(2),
    })
}
