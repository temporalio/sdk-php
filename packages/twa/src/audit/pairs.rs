use super::audit_world;
use super::second::{SecondWorld, improve, is_found};
use crate::breadth::Breadth;
use crate::error::Result;
use crate::{ModelOptions, Outcome};

const NOTE: &str = "The run needs a list with two elements or the integer 2 in an input.";

pub(super) fn add_pairs(second: &SecondWorld, options: &ModelOptions, outcomes: &mut [Outcome]) -> Result<()> {
    if outcomes.iter().all(is_found) {
        return Ok(());
    }
    let (world, ..) = audit_world(second.project, second.class, &ModelOptions { breadth: Breadth::Pairs, ..options.clone() })?;
    let mut found = second.check(&world)?;
    for message in found.iter_mut().filter_map(|outcome| outcome.message.as_mut()) {
        *message = format!("{message} {NOTE}");
    }
    improve(outcomes, found);

    Ok(())
}
