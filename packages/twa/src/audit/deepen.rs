use super::ladder::{Claim, Climbed, Rung, Search, climb};
use super::worlds::Worlds;
use super::{DROPPED, FIRST_BOUND, LAST_BOUND, RUN_LIMITS_PER_CLASS, at_the_last_bound, limited, without};
use crate::checks::starts;
use crate::children::spent;
use crate::error::Result;
use crate::model::merged::Merged;
use crate::{Cases, Model, ModelOptions, Outcome, Verdict};
use serde_json::json;
use std::path::Path;
use std::time::Duration;

const MERGED: &str = "Merged";
const PART_OF_THE_LIMIT_WITHOUT_A_BOUND: u32 = 4;
const SMALLEST_PERCENT_OF_THE_LIMIT: u32 = 15;

pub(crate) struct Deepening<'a, 'b> {
    pub worlds: &'a mut Worlds<'b>,
    pub first: usize,
    pub path: &'a Path,
    pub is_cut: bool,
    pub seconds: u64,
}

struct Rounds<'r, 'a, 'b, F> {
    deepening: &'r mut Deepening<'a, 'b>,
    options: F,
    started: Duration,
}

impl<F> Rounds<'_, '_, '_, F> {
    fn time_limit(&self, world: usize) -> Duration {
        let longest: Vec<_> = self.deepening.worlds.entered.iter().map(|world| world.longest).collect();
        time_limit(Duration::from_secs(self.deepening.seconds), &longest[..world])
    }
}

impl<F: Fn(&ModelOptions) -> ModelOptions> Search for Rounds<'_, '_, '_, F> {
    fn check(&mut self, rung: &Rung) -> Result<Vec<Outcome>> {
        let Deepening { worlds, path, .. } = &self.deepening;
        let options = (self.options)(&worlds.entered[rung.world].options);
        let round = ModelOptions {
            max_operations: Some(rung.bound),
            without_sampling: rung.bound > FIRST_BOUND,
            only_checks: rung.checks.clone().or(options.only_checks),
            ..options
        };

        let started = spent();
        let outcomes = Cases::convert(worlds.project, worlds.class, &round)?.check_until(path, Some(spent() + self.time_limit(rung.world)))?;
        if !outcomes.iter().any(limited) {
            let world = &mut self.deepening.worlds.entered[rung.world];
            world.longest = world.longest.max(Some(spent() - started));
        }

        Ok(outcomes)
    }

    fn check_without_a_bound(&mut self, world: usize, checks: Vec<String>) -> Result<Merged> {
        let Deepening { worlds, path, .. } = &self.deepening;
        let options = ModelOptions { merged: Some(checks), without_sampling: true, ..(self.options)(&worlds.entered[world].options) };
        let deadline = spent() + self.time_limit(world) / PART_OF_THE_LIMIT_WITHOUT_A_BOUND;

        Model::convert(worlds.project, worlds.class, &options)?.merge(&path.join(MERGED), Some(deadline))
    }

    fn enters_after(&mut self, world: usize) -> Result<Option<usize>> {
        self.started = spent();
        let next = self.deepening.worlds.needed.max(world + 1);

        Ok(self.deepening.worlds.enters(next)?.then_some(next))
    }

    fn goes_deeper(&self, world: usize) -> bool {
        world >= self.deepening.worlds.needed && spent() - self.started < self.time_limit(world) * RUN_LIMITS_PER_CLASS
    }
}

impl Deepening<'_, '_> {
    pub(super) fn climb(&mut self, options: impl Fn(&ModelOptions) -> ModelOptions) -> Result<Climbed> {
        let (first, last_bound) = (self.first, if self.is_cut { FIRST_BOUND } else { LAST_BOUND });
        climb(first, last_bound, &mut Rounds { deepening: self, options, started: spent() })
    }

    pub fn outcomes(&mut self, options: impl Fn(&ModelOptions) -> ModelOptions) -> Result<Vec<Outcome>> {
        let climbed = self.climb(options)?;

        Ok(told(climbed.claims, self.first, self.worlds))
    }
}

fn time_limit(limit: Duration, longest_of_the_stronger_worlds: &[Option<Duration>]) -> Duration {
    let longest = longest_of_the_stronger_worlds.iter().flatten().max();
    longest.map_or(limit, |longest| Duration::from_secs(longest.as_secs()).max(limit * SMALLEST_PERCENT_OF_THE_LIMIT / 100).min(limit))
}

pub(super) fn told(claims: Vec<Claim>, class_world: usize, worlds: &Worlds) -> Vec<Outcome> {
    claims.into_iter().map(|claim| tell(claim, class_world, worlds)).collect()
}

fn tell(claim: Claim, class_world: usize, worlds: &Worlds) -> Outcome {
    let bounds = bounds(&claim, class_world, worlds);
    let Claim { world, bound, mut outcome, .. } = claim;
    if bound >= Some(LAST_BOUND) {
        outcome = at_the_last_bound(outcome);
    }
    if world == class_world {
        return outcome;
    }
    if outcome.verdict == Verdict::Violated {
        give_values(&mut outcome, worlds, world);
    }
    if let Some(bounds) = bounds {
        if outcome.verdict == Verdict::Violated && outcome.check.starts_with(starts::PREFIX) && worlds.drops_values(world) {
            outcome.verdict = Verdict::Undetermined;
        }
        outcome.message = Some(outcome.message.map_or(bounds.clone(), |message| format!("{message} {bounds}")));
    }

    outcome
}

pub(super) fn bounds(claim: &Claim, class_world: usize, worlds: &Worlds) -> Option<String> {
    if claim.world <= class_world || claim.outcome.verdict == Verdict::Undetermined {
        return None;
    }
    let dropped = if worlds.drops_values(claim.world) { without(&[DROPPED.into()]) } else { String::new() };

    let bound = claim.bound.map_or(String::new(), |bound| format!(" and maxOperations = {bound}"));

    Some(format!("This answer is for one event in a batch{bound}.{dropped}"))
}

fn give_values(outcome: &mut Outcome, worlds: &Worlds, world: usize) {
    if let Some(event) = outcome.trace.first_mut().and_then(|step| step.events.get_mut(0))
        && let Some((_, values)) = worlds.entered[world].model.arguments.tuples().into_iter().find(|(name, _)| *name == event["arguments"].as_str())
    {
        event["arguments"] = json!(values);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(10);

    #[test]
    fn first_world_has_the_limit_of_the_command() {
        assert_eq!(time_limit(LIMIT, &[]), LIMIT);
    }

    #[test]
    fn weaker_world_has_the_whole_seconds_of_the_longest_complete_round_before_it() {
        assert_eq!(time_limit(LIMIT, &[Some(Duration::from_millis(3700))]), Duration::from_secs(3));
    }

    #[test]
    fn weaker_world_has_no_more_than_the_limit_of_the_command() {
        assert_eq!(time_limit(LIMIT, &[Some(Duration::from_secs(11))]), LIMIT);
    }

    #[test]
    fn weaker_world_after_a_short_round_has_a_part_of_the_limit_of_the_command() {
        assert_eq!(time_limit(LIMIT, &[Some(Duration::from_millis(3))]), Duration::from_millis(1500));
    }

    #[test]
    fn world_after_a_world_without_a_complete_round_has_the_limit_of_the_command() {
        assert_eq!(time_limit(LIMIT, &[None]), LIMIT);
    }
}
