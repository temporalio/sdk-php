use super::Facts;
use std::collections::BTreeSet;
use twa_ir::effect::Read;
use twa_ir::graph::{BlockId, FunctionId, Instruction, Nothing, Step};
use twa_ir::questions::{At, Reading};
use twa_ir::values::{Bound, Engine, Entry};
use twa_php::bind::Bind;
use twa_temporal::library::Library;
use twa_temporal::sdk;

type Place = (FunctionId, BlockId, Option<u32>);

pub(super) struct Replay(BTreeSet<Place>);

impl Replay {
    fn of(bind: &Bind<'_>, started: &[Entry]) -> Option<Self> {
        let bind = bind.with_library(&Library::Replay);
        let engine = Engine::new(&bind, started);

        engine.left_out().is_empty().then(|| Self(places(&engine.bound())))
    }

    fn reaches(&self, at: At<'_>) -> bool {
        self.0.contains(&(at.own.key.function, at.place.block, at.site().map(|site| site.step)))
    }

    fn reads(&self, reading: &Reading) -> bool {
        self.0.contains(&(reading.site.function, reading.site.block as usize, Some(reading.site.step)))
    }
}

impl Facts<'_> {
    pub fn repeated_outputs(&self) -> impl Iterator<Item = &Reading> {
        self.replayed_readings(Read::Output).filter(|reading| !self.is_only_in_the_first_run(reading))
    }

    pub fn asks_for_a_replay(&self) -> bool {
        self.bound.routines().any(|own| own.routine.blocks.iter().flat_map(|block| &block.steps).any(is_replaying))
    }

    fn is_only_in_the_first_run(&self, reading: &Reading) -> bool {
        let replay = self.replay.get_or_init(|| self.asks_for_a_replay().then(|| Replay::of(self.bind, &self.started)).flatten());
        let Some(replay) = replay else { return false };
        let left = || self.left_first_run.get_or_init(|| self.left(self.readings(Read::Output), |at| !replay.reaches(at)));

        !replay.reads(reading) && !left().has(reading)
    }
}

pub fn is_replaying(step: &Step<Nothing>) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if &*row.name == sdk::IS_REPLAYING)
}

fn places(bound: &Bound) -> BTreeSet<Place> {
    let mut places = BTreeSet::new();
    for own in bound.routines() {
        for (block, sites) in own.sites.iter().enumerate().filter(|(block, _)| own.reached[*block]) {
            let steps = sites.iter().map(|site| Some(site.step)).chain([None]);
            places.extend(steps.map(|step| (own.key.function, block, step)));
        }
    }

    places
}
