use super::Worlds;
use super::outcome::{Outcome, Verdict};
use crate::checks::{Check, Kind};
use crate::model::Model;
use std::io::Result;

const PAIRS: &str = "The run needs a list with two elements or the integer 2 in an input.";

pub fn pairs(worlds: &Worlds, model: &Model, outcomes: &mut [Outcome]) -> Result<()> {
    let Some(model) = model.with_pairs(open_checks(model, outcomes)) else { return Ok(()) };
    for mut found in worlds.world("pairs", &model)?.outcomes()? {
        let is_reached = kind(&model, &found) == Kind::Reaches;
        let new = if is_reached { Verdict::Holds } else { Verdict::Violated };
        if [new, Verdict::Possible].contains(&found.verdict) {
            found.reasons.push(PAIRS.into());
            replace(outcomes, found);
        }
    }

    Ok(())
}

pub fn exceptions(worlds: &Worlds, model: &Model, outcomes: &mut [Outcome]) -> Result<()> {
    let Some(model) = model.with_exceptions(open_checks(model, outcomes)) else { return Ok(()) };
    for found in worlds.world("exceptions", &model)?.outcomes()?.into_iter().filter(|found| found.verdict == Verdict::Possible) {
        replace(outcomes, found);
    }

    Ok(())
}

fn open_checks(model: &Model, outcomes: &[Outcome]) -> Vec<Check> {
    let is_open = |check: &&Check| {
        let open = if check.kind == Kind::Reaches { Verdict::Violated } else { Verdict::Holds };

        outcomes.iter().any(|outcome| outcome.check == check.name && [open, Verdict::Undetermined].contains(&outcome.verdict))
    };

    model.checks.iter().filter(is_open).cloned().collect()
}

fn kind(model: &Model, outcome: &Outcome) -> Kind {
    model.checks.iter().find(|check| check.name == outcome.check).expect("a check of the model").kind
}

fn replace(outcomes: &mut [Outcome], found: Outcome) {
    if let Some(own) = outcomes.iter_mut().find(|outcome| outcome.check == found.check) {
        *own = found;
    }
}
