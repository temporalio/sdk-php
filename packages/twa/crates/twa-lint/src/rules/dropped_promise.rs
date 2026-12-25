use crate::facts::{Facts, Lost, construct};
use crate::rule::{Definition, Found, Rule};
use twa_ir::engine::ContextId;
use twa_ir::graph::Instruction;
use twa_ir::questions::{goes_on, is_unused};
use twa_temporal::sdk;

const LOCK: &str = "The workflow does not wait for the lock, so the code after this line runs while another call holds the lock. Write yield before it.";

pub struct DroppedPromise;

impl Rule for DroppedPromise {
    fn definition(&self) -> Definition {
        Definition {
            code: "dropped-promise",
            reason: "dropped promise",
            message: "The workflow does not wait for it, so its error is lost and it can stop when the workflow ends. Use yield.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let mut found = vec![];
        for (context, own) in (0..).map(ContextId).zip(facts.bound.routines()) {
            for (step, block) in own.routine.blocks.iter().enumerate().flat_map(|(id, block)| block.steps.iter().map(move |step| (step, id))) {
                if let (Instruction::Compute(row, _), Some(into)) = (&step.instruction, step.into)
                    && sdk::is_waited(&row.name)
                    && is_unused(&own.routine, into)
                    && goes_on(&own.routine, block)
                {
                    found.push(Found::in_code(context, step.line, construct(&row.name)));
                }
            }
        }
        found.extend(facts.lost(Lost::Promise).into_iter().map(Found::by_act));
        found.extend(facts.lost(Lost::Lock).into_iter().map(|act| Found { message: Some(LOCK), ..Found::by_act(act) }));

        found
    }
}
