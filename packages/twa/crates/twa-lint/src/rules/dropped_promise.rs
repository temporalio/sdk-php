use crate::facts::{Facts, construct, needs_yield};
use crate::rule::{Definition, Found, Rule};
use twa_ir::engine::ContextId;
use twa_ir::graph::Instruction;
use twa_ir::questions::{goes_on, is_unused};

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
                    && needs_yield(&row.name)
                    && is_unused(&own.routine, into)
                    && goes_on(&own.routine, block)
                {
                    found.push(Found::in_code(context, step.line, construct(&row.name)));
                }
            }
        }
        let lost = facts.lost_promises().into_iter();

        found.into_iter().chain(lost.map(|act| Found { unknown: act.unknown, ..Found::in_code(act.context, act.line, act.construct) })).collect()
    }
}
