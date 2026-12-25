use super::Worlds;
use super::open_end::OPEN;
use super::outcome::{Outcome, Verdict};
use crate::model::Model;
use std::io::Result;

const FINISHES: &str = "StandardFinishes";

pub fn finishes(worlds: &Worlds, model: &Model, outcomes: &mut [Outcome]) -> Result<()> {
    let Some(own) = outcomes.iter_mut().find(|outcome| outcome.is(FINISHES, Verdict::Undetermined) && outcome.reasons == [OPEN]) else {
        return Ok(());
    };
    let mut found = worlds.world("each-message", &model.with_each_message_once())?.outcomes()?;
    if found.iter().all(|outcome| outcome.verdict == Verdict::Holds) {
        *own = Outcome::new(FINISHES, Verdict::Holds, found.drain(..).flat_map(|outcome| outcome.reasons).collect());
    }

    Ok(())
}
