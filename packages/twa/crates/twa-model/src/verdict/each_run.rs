use super::decide::World;
use super::loops::Loops;
use super::outcome::{Outcome, Verdict};
use crate::checks::{Check, FAILURE, Kind};
use crate::search::Answer;
use std::io::Result;

impl Check {
    fn in_each_run_without_a_failure(&self) -> Self {
        Self { formula: format!("<>(~({}) \\/ \"{FAILURE}\" \\in state.guessed)", self.formula), kind: Kind::Ends, ..self.clone() }
    }
}

pub fn gets_there(world: &World, outcomes: &mut [Outcome]) -> Result<()> {
    let is_open = |check: &&Check| check.kind == Kind::Reaches && outcomes.iter().any(|outcome| outcome.is(&check.name, Verdict::Possible));
    let open: Vec<_> = world.model.checks.iter().filter(is_open).collect();
    if open.is_empty() || !world.is_complete()? {
        return Ok(());
    }
    for check in open {
        let mut loops = Loops::default();
        match loops.answer(world, &check.in_each_run_without_a_failure())? {
            Answer::Absent => {
                let own = outcomes.iter_mut().find(|outcome| outcome.check == check.name).expect("an outcome of the same check");
                *own = Outcome::new(&check.name, Verdict::Holds, loops.reason(world));
            }
            Answer::Found(_) => {}
            Answer::Unknown(_) => break,
        }
    }

    Ok(())
}
