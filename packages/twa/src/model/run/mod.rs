mod child;
mod folder;
mod state;

pub use child::{CHECK_ONE_MODEL, check_one_model};
pub use state::{Moment, State};

use super::question::Question;
use super::table::{MODULE, Table, configuration, module};
use folder::Folder;
use state::Verdict;
use std::error::Error;
use std::path::Path;
use std::process::Command;

const WORKFLOW: &str = include_str!("../Workflow.tla");
const IS_SMALL: &str = "IsSmall";

pub enum Found {
    Nothing,
    TooLarge,
    Error(Question, Vec<Moment>),
}

pub fn search(
    program: &Path,
    largest: usize,
    table: &Table,
    questions: &[Question],
) -> Result<Found, Box<dyn Error + Send + Sync>> {
    let invariants = questions.iter().map(|question| question.invariant());
    let invariants = [IS_SMALL].into_iter().chain(invariants).collect::<Vec<_>>();
    let folder = Folder::with(&[
        ("Workflow.tla".to_string(), WORKFLOW),
        (format!("{MODULE}.tla"), &module(table)),
        (
            format!("{MODULE}.cfg"),
            &configuration(table, &invariants, largest),
        ),
    ])?;
    let output = Command::new(program)
        .arg(CHECK_ONE_MODEL)
        .arg(folder.path())
        .output()?;
    let verdict: Verdict = serde_json::from_slice(&output.stdout).map_err(|_| {
        let error = String::from_utf8_lossy(&output.stderr);
        format!("the check of a model gave no answer: {error}")
    })?;
    if verdict.status == "ok" {
        return Ok(Found::Nothing);
    }
    let name = verdict.name.unwrap_or_default();
    if name == IS_SMALL {
        return Ok(Found::TooLarge);
    }
    let mut questions = questions.iter();
    match questions.find(|question| question.invariant() == name) {
        Some(question) => Ok(Found::Error(*question, verdict.trace)),
        None => {
            let message = verdict.message.unwrap_or(verdict.status);
            Err(format!("the check of a model failed: {message}").into())
        }
    }
}
