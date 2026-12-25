use crate::checks::{self, WATCH};
use crate::php::tested_classes;
use crate::sdk;
use std::collections::BTreeSet;
use twa_ir::graph::{BlockId, Instruction, Nothing, Operand, Register, Routine, Row, Step};
use twa_ir::value::Classes;
use twa_ir::values::{Bound, BoundRoutine};

const CANCELED: &str = "Temporal\\Exception\\Failure\\CanceledFailure";
const GET_VERSION: &str = "Temporal\\Workflow::getVersion";
const SCOPES: [&str; 2] = ["Temporal\\Workflow::async", "Temporal\\Workflow::asyncDetached"];

pub fn asks(bound: &Bound, classes: &dyn Classes) -> checks::Facts {
    let has_call =
        |is: &dyn Fn(&Row) -> bool| bound.routines().flat_map(steps).any(|step| matches!(&step.instruction, Instruction::Compute(row, _) if is(row)));
    let is_scope = |row: &Row| SCOPES.contains(&&*row.name);

    checks::Facts {
        has_awaits: has_call(&|row| sdk::method(&row.name).is_some_and(|method| method.awaits)),
        has_versions: has_call(&|row| &*row.name == GET_VERSION),
        has_compensations: bound.routines().any(|own| WATCH.slot_of(&own.routine).is_some()),
        handles_cancellation: has_call(&is_scope) || bound.routines().any(|own| catches_cancellation(own, classes)),
        ..checks::Facts::default()
    }
}

fn steps(own: &BoundRoutine) -> impl Iterator<Item = &Step<Nothing>> {
    own.routine.blocks.iter().zip(&own.reached).filter(|(_, is_reached)| **is_reached).flat_map(|(block, _)| &block.steps)
}

fn catches_cancellation(own: &BoundRoutine, classes: &dyn Classes) -> bool {
    let handlers: BTreeSet<BlockId> =
        own.routine.blocks.iter().zip(&own.reached).filter(|(_, is_reached)| **is_reached).filter_map(|(block, _)| block.handler).collect();

    handlers.into_iter().any(|handler| {
        let Some(error) = own.routine.blocks[handler].error else { return false };
        let caught = caught(&own.routine, error);

        caught.is_empty() || caught.iter().any(|class| classes.is_a(CANCELED, class) || classes.is_a(class, CANCELED))
    })
}

fn caught(routine: &Routine<Nothing>, error: Register) -> BTreeSet<String> {
    let tests = routine.blocks.iter().flat_map(|block| &block.steps).filter_map(|step| match &step.instruction {
        Instruction::Compute(row, operands) if operands.first() == Some(&Operand::Register(error)) => tested_classes(row, operands),
        _ => None,
    });

    tests.flatten().collect()
}
