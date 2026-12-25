use std::collections::BTreeMap;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Instruction, Operand};
use twa_ir::questions::{Caller, Ways};
use twa_ir::values::{Bound, BoundRoutine, CallSite};
use twa_temporal::sdk;

pub fn is_closure(own: &BoundRoutine, call: CallSite) -> bool {
    let steps = &own.routine.blocks[call.block].steps;
    let Some(result) = steps[call.step].into else { return false };

    steps[call.step..].iter().chain(own.cut.get(&call).into_iter().flatten()).any(|step| match &step.instruction {
        Instruction::Compute(row, operands) => &*row.name == sdk::SIDE_EFFECT && operands.contains(&Operand::Register(result)),
        _ => false,
    })
}

pub(super) fn closures(bound: &Bound, ways: &Ways) -> BTreeMap<ContextId, Option<Caller>> {
    let mut closures = BTreeMap::new();
    for context in ways.contexts() {
        let own = bound.routine(context);
        for (call, targets) in own.calls.iter().filter(|(call, _)| is_closure(own, **call)) {
            let line = own.routine.blocks[call.block].steps[call.step].line;
            for target in targets {
                closures.entry(*target).or_insert(Some(Caller { context, line, unknown: None }));
            }
        }
    }

    closures
}
