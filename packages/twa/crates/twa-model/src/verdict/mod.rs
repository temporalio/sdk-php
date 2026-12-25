mod assumed;
mod assumptions;
mod can_finish;
mod claims;
mod cleanup;
mod decide;
mod each_message;
mod each_run;
mod endless;
mod loops;
mod open_end;
mod other_worlds;
mod outcome;
mod php_error;
mod starts;
mod trace;
mod value;

pub use outcome::{Outcome, Verdict};

use crate::model::Model;
use crate::search::{Budget, Time};
use decide::World;
use std::io::Result;
use std::path::Path;
use std::time::Duration;

pub fn verdicts(checker: &Path, folder: &Path, model: &Model, budget: Budget, limit: Duration) -> Result<Vec<Outcome>> {
    let after_cancel = model.facts.handles_cancellation.then(|| model.after_cancel());
    let checks = model.checks.len() + after_cancel.as_ref().map_or(0, |model| model.checks.len());
    let time = Time::of_a_class(limit * checks as u32);
    let worlds = Worlds { checker, folder, budget, time: &time };
    let base = worlds.world("base", model)?;
    let mut outcomes = base.outcomes()?;
    each_message::finishes(&worlds, model, &mut outcomes)?;
    can_finish::holds_when_each_run_ends(&mut outcomes);
    php_error::explain_that_no_run_finishes(&mut outcomes);
    other_worlds::pairs(&worlds, model, &mut outcomes)?;
    if model.facts.has_versions {
        starts::add(&worlds, ("starts-of-old-versions", model, Model::with_minimum_versions), &mut outcomes)?;
    }
    if let Some(after_cancel) = after_cancel {
        starts::add(&worlds, ("starts-after-cancel", model, Model::with_cancel), &mut outcomes)?;
        outcomes.extend(worlds.world("after-cancel", &after_cancel)?.outcomes()?);
        endless::ends_only_after_a_cancellation(&worlds, model, &mut outcomes)?;
    }
    cleanup::needs_known_calls(&mut outcomes, &model.facts.unknown_cleanups);
    other_worlds::exceptions(&worlds, model, &mut outcomes)?;
    each_run::gets_there(&base, &mut outcomes)?;
    claims::name(&mut outcomes, &model.checks, &model.facts.claims);

    Ok(outcomes)
}

struct Worlds<'a> {
    checker: &'a Path,
    folder: &'a Path,
    budget: Budget,
    time: &'a Time,
}

impl Worlds<'_> {
    fn world<'m>(&'m self, name: &str, model: &'m Model) -> Result<World<'m>> {
        World::new(self.checker, &self.folder.join(name), model, self.budget, self.time)
    }
}
