use super::Worlds;
use super::outcome::{Outcome, Verdict};
use crate::checks::{Check, Kind};
use crate::model::Model;
use std::io::Result;

type With = fn(&Model, Vec<Check>) -> Model;

const FINISH: &str = "StandardCanFinish";

pub fn add(worlds: &Worlds, (name, model, with): (&str, &Model, With), outcomes: &mut [Outcome]) -> Result<()> {
    let is_missing = |name: &str| name != FINISH && outcomes.iter().any(|outcome| outcome.check == name && outcome.verdict != Verdict::Holds);
    let missing: Vec<_> = model.checks.iter().filter(|check| check.kind == Kind::Reaches && is_missing(&check.name)).cloned().collect();
    if missing.is_empty() {
        return Ok(());
    }
    for found in worlds.world(name, &with(model, missing))?.outcomes()? {
        let own = outcomes.iter_mut().find(|outcome| outcome.check == found.check).expect("an outcome of the same check");
        if found.verdict == Verdict::Holds || own.verdict == Verdict::Violated {
            *own = found;
        }
    }

    Ok(())
}
