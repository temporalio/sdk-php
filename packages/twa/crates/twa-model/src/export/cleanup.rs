use super::body::Body;
use super::last::method;
use super::sources::Sources;
use crate::sdk::Form;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{BlockId, Constant, End, Instruction, Meaning, Nothing, Operand, Register, Routine};

const CALLS: [&str; 2] = ["Call", "Stub"];

type Known = BTreeMap<Register, Constant>;

pub(super) fn cleanups(body: &Body, sources: &Sources) -> impl Iterator<Item = (String, String)> {
    let cleanup = cleanup(&body.routine);
    let commands = body.layout.leaders().filter_map(move |leader| {
        let line = lines(body, leader).into_iter().find(|(block, _)| cleanup.contains(block))?.1;

        Some((body.block_name(leader), sources.text(line).into()))
    });

    commands.collect::<Vec<_>>().into_iter()
}

pub(super) fn unknown_cleanups(body: &Body, sources: &Sources) -> Vec<String> {
    let blocks = cleanup(&body.routine).into_iter().map(|block| &body.routine.blocks[block]);
    let unknown = blocks.flat_map(|block| &block.steps).filter_map(|step| match &step.instruction {
        Instruction::Unknown { kind, reason, .. } if CALLS.contains(&&**kind) => Some(format!("{reason} at {}", sources.text(step.line))),
        _ => None,
    });

    unknown.collect()
}

fn cleanup(routine: &Routine<Nothing>) -> BTreeSet<BlockId> {
    let normal = reach(routine, 0, &Known::new());
    let handlers: BTreeSet<_> = routine.blocks.iter().filter_map(|block| block.handler).collect();
    let mut cleanup = BTreeSet::new();
    for handler in handlers {
        let known = copied(routine, handler);
        let reached = reach(routine, handler, &known);
        cleanup.extend(reached.into_iter().filter(|block| !known.is_empty() || !normal.contains(block)));
    }

    cleanup
}

fn copied(routine: &Routine<Nothing>, block: BlockId) -> Known {
    let copies = routine.blocks[block].steps.iter().filter_map(|step| match &step.instruction {
        Instruction::Compute(row, operands) if row.meaning == Meaning::Copy => match &operands[..] {
            [Operand::Constant(constant)] => Some((step.into?, constant.clone())),
            _ => None,
        },
        _ => None,
    });

    copies.collect()
}

fn reach(routine: &Routine<Nothing>, start: BlockId, known: &Known) -> BTreeSet<BlockId> {
    let mut reached = BTreeSet::new();
    let mut pending = vec![start];
    while let Some(block) = pending.pop() {
        if reached.insert(block) {
            pending.extend(successors(routine, block, known));
        }
    }

    reached
}

fn successors(routine: &Routine<Nothing>, block: BlockId, known: &Known) -> Vec<BlockId> {
    let end = &routine.blocks[block].end;
    let End::Branch { condition: Operand::Register(condition), then, otherwise } = end else { return end.successors() };
    let test = routine.blocks[block].steps.iter().rfind(|step| step.into == Some(*condition)).map(|step| &step.instruction);
    let Some(Instruction::Compute(row, operands)) = test else { return end.successors() };
    let constants: Option<Vec<_>> = operands.iter().map(|operand| constant(operand, known)).collect();
    match constants.zip(row.fold).and_then(|(constants, fold)| fold(&constants)) {
        Some(Constant::Bool(true)) => vec![*then],
        Some(Constant::Bool(false)) => vec![*otherwise],
        _ => end.successors(),
    }
}

fn constant(operand: &Operand, known: &Known) -> Option<Constant> {
    match operand {
        Operand::Constant(constant) => Some(constant.clone()),
        Operand::Register(register) => known.get(register).cloned(),
        _ => None,
    }
}

fn lines(body: &Body, leader: BlockId) -> Vec<(BlockId, u32)> {
    let mut lines = vec![];
    let mut pending = vec![leader];
    while let Some(id) = pending.pop() {
        let block = &body.routine.blocks[id];
        let command = block.steps.last().filter(|step| method(step).is_some_and(|method| matches!(method.form, Form::Command(_))));
        match command {
            Some(step) => lines.push((id, step.line)),
            None => pending.extend(block.end.successors().into_iter().filter(|next| !body.layout.is_leader(*next))),
        }
    }

    lines
}
