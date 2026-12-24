use super::STEP_END;
use super::message::Failure;
use super::rule::{Call, Expression};
use serde::{Deserialize, Serialize};

pub struct Check {
    pub rule: String,
    pub name: String,
    pub definition: String,
    pub formula: String,
    pub temporal: bool,
    pub holds: bool,
    pub failure: Failure,
    pub verdict: Verdict,
    pub counted: Vec<(String, String)>,
    pub logged: bool,
    pub queried: Vec<Call>,
    pub test: Test,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Holds,
    Violated,
    Vacuous,
    Undetermined,
    Possible,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Test {
    Always(Expression),
    Exists { test: Expression, uncut: bool },
    Eventually(Expression),
    Finishes,
    LeadsTo(Expression, Expression),
    Step(Expression, Expression),
}

impl Check {
    pub(super) fn new(rule: &str, name: String, temporal: bool, holds: bool, failure: Failure, verdict: Verdict, test: Test) -> Self {
        Self {
            rule: rule.into(),
            definition: name.clone(),
            name,
            formula: String::new(),
            temporal,
            holds,
            failure,
            verdict,
            counted: vec![],
            logged: false,
            queried: vec![],
            test,
        }
    }

    pub fn standard(name: &str, formula: String, temporal: bool, holds: bool, failure: Failure, test: Test) -> Self {
        Self { formula, ..Self::new(name, name.into(), temporal, holds, failure, Verdict::Violated, test) }
    }

    pub fn without_a_guess(&self) -> String {
        match self.formula.strip_prefix("[][").and_then(|text| text.strip_suffix(STEP_END)).filter(|_| matches!(self.test, Test::Step(..))) {
            Some(step) => format!("[][state'.guessed \\/ ({step}){STEP_END}"),
            None => or_guessed(&self.definition, self.temporal),
        }
    }
}

impl Test {
    pub fn never(test: Expression) -> Self {
        Self::Always(Expression::Not(Box::new(test)))
    }

    pub fn never_at_the_end(test: Expression) -> Self {
        Self::never(Expression::And(vec![Expression::Finished, test]))
    }
}

pub fn or_guessed(formula: &str, temporal: bool) -> String {
    if temporal { format!("<>(state.guessed) \\/ ({formula})") } else { format!("state.guessed \\/ ({formula})") }
}
