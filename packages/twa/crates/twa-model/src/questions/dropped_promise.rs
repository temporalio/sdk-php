use super::{Asked, Found};
use crate::sdk;
use twa_ir::engine::ContextId;
use twa_ir::graph::Instruction;
use twa_ir::questions::{goes_on, is_unused};

const MESSAGE: &str = "The workflow does not wait for it, so its error is lost and it can stop when the workflow ends. Use yield.";
const TIMER: &str = "Temporal\\Workflow::timer";
const RESULT: &str = "Temporal\\Workflow\\ChildWorkflowStubInterface::getResult";

pub fn found(asked: &Asked) -> Vec<Found> {
    let mut found = vec![];
    for (context, own) in (0..).map(ContextId).zip(asked.bound.routines()) {
        for (step, block) in own.routine.blocks.iter().enumerate().flat_map(|(id, block)| block.steps.iter().map(move |step| (step, id))) {
            if let (Instruction::Compute(row, _), Some(into)) = (&step.instruction, step.into)
                && needs_yield(&row.name)
                && is_unused(&own.routine, into)
                && goes_on(&own.routine, block)
            {
                found.push(Found::new(context, step.line, format!("{}()", row.name), "dropped promise", MESSAGE));
            }
        }
    }

    found
}

fn needs_yield(row: &str) -> bool {
    matches!(row, TIMER | RESULT) || sdk::method(row).is_some_and(|method| method.awaits || method.operation.is_some() && !row.contains("Nexus"))
}
