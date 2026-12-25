use super::second::{answers_to_open_checks, improve, is_open};
use super::worlds::Worlds;
use crate::breadth::Breadth;
use crate::error::Result;
use crate::{ModelOptions, Outcome, Project};
use std::path::Path;

const NOTE: &str = "The run needs a list with two elements or the integer 2 in an input.";

pub(super) fn add_pairs(project: &Project, class: &str, path: &Path, options: &ModelOptions, seconds: u64, outcomes: &mut [Outcome]) -> Result<()> {
    if !outcomes.iter().any(is_open) {
        return Ok(());
    }
    let mut worlds = Worlds::one(project, class, ModelOptions { breadth: Breadth::Pairs, ..options.clone() })?;
    let mut found = answers_to_open_checks(&mut worlds, path, seconds, outcomes)?;
    for message in found.iter_mut().filter_map(|outcome| outcome.message.as_mut()) {
        *message = format!("{message} {NOTE}");
    }
    improve(outcomes, found);

    Ok(())
}
