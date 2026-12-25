use super::own;
use super::sources::Sources;
use crate::sdk::{self, Form};
use crate::table::Table;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Block, BlockId, End, Instruction, Nothing, Operand, Routine, Step};
use twa_ir::values::Bound;

const ANY: &str = "Exception";
const ROOTS: [&str; 2] = ["Exception", "Throwable"];
const OF_THE_SDK: &str = "Temporal\\Exception\\";

#[derive(Default)]
pub(super) struct Raised {
    pub has_exceptions: bool,
    pub silent: BTreeSet<String>,
}

#[derive(Default)]
pub(super) struct Exceptions {
    updates: BTreeSet<ContextId>,
    waiting: BTreeSet<String>,
}

impl Exceptions {
    pub fn new(bound: &Bound, table: &dyn Table, updates: BTreeSet<ContextId>) -> Self {
        let mut waiting = BTreeSet::new();
        for own in bound.routines() {
            let suspends = own.routine.blocks.iter().zip(&own.reached).filter(|(block, is_reached)| **is_reached && matches!(block.end, End::Suspend { .. }));
            waiting.extend(suspends.flat_map(|(block, _)| accepted(&own.routine, block.handler, table)));
        }

        Self { updates, waiting }
    }

    pub fn raise(&self, routine: &mut Routine<Nothing>, context: ContextId, is_entry: bool, table: &dyn Table, sources: &Sources) -> Raised {
        let mut own = if routine.is_coroutine && !is_entry { self.waiting.clone() } else { BTreeSet::new() };
        if self.updates.contains(&context) {
            own.insert(ANY.into());
        }
        let mut silent = BTreeSet::new();
        let count = routine.blocks.len();
        for id in 0..count {
            for position in (0..routine.blocks[id].steps.len()).rev() {
                let Some(call) = unknown(&routine.blocks[id].steps[position], table) else { continue };
                let classes: BTreeSet<_> = accepted(routine, routine.blocks[id].handler, table).union(&own).cloned().collect();
                if classes.is_empty() {
                    silent.insert(format!("{call} at {} raises no exception", sources.text(routine.blocks[id].steps[position].line)));
                }
                for class in classes {
                    split(routine, (id, position), &class, &call, sources);
                }
            }
        }

        Raised { has_exceptions: routine.blocks.len() > count, silent }
    }
}

fn unknown(step: &Step<Nothing>, table: &dyn Table) -> Option<String> {
    match &step.instruction {
        Instruction::Compute(row, _) if row.can_throw && !own::is_own(row) && table.text(row).is_none() => {
            let is_known = sdk::method(&row.name).is_some_and(|method| !matches!(method.form, Form::Value(_)));

            (!is_known).then(|| row.name.to_string())
        }
        Instruction::Call(..) => Some("a call".into()),
        Instruction::Unknown { reason, .. } => Some(reason.to_string()),
        _ => None,
    }
}

fn accepted(routine: &Routine<Nothing>, handler: Option<BlockId>, table: &dyn Table) -> BTreeSet<String> {
    let mut accepted = BTreeSet::new();
    for handler in std::iter::successors(handler, |handler| routine.blocks[*handler].handler) {
        let Some(error) = routine.blocks[handler].error else { continue };
        let tests = routine.blocks.iter().flat_map(|block| &block.steps).filter_map(|step| match &step.instruction {
            Instruction::Compute(row, operands) if operands.first() == Some(&Operand::Register(error)) => table.tested_classes(row, operands),
            _ => None,
        });
        let classes: BTreeSet<_> = tests.flatten().collect();
        let has_all = classes.is_empty() || classes.iter().any(|class| ROOTS.contains(&class.as_str()));
        accepted.extend(if has_all { Some(ANY.into()) } else { None });
        accepted.extend(classes.into_iter().filter(|class| !ROOTS.contains(&class.as_str()) && !class.starts_with(OF_THE_SDK)));
        if has_all {
            break;
        }
    }

    accepted
}

fn split(routine: &mut Routine<Nothing>, (id, position): (BlockId, usize), class: &str, call: &str, sources: &Sources) {
    let (question, error) = (routine.registers, routine.registers + 1);
    routine.registers += 2;
    let next = routine.blocks.len();
    let block = &mut routine.blocks[id];
    let rest = block.steps.split_off(position);
    let line = rest[0].line;
    let step = |into, instruction| Step { into, instruction, line };
    block.steps.push(step(Some(question), own::compute(own::MAY_RAISE, vec![])));
    let end = std::mem::replace(&mut block.end, End::Branch { condition: Operand::Register(question), then: next, otherwise: next + 1 });
    let after = |steps, end| Block { steps, end, line, handler: block.handler, error: None, abandon: block.abandon };
    let place = [call, class, sources.text(line)].map(Operand::text).into();
    let raise = vec![
        step(None, own::compute(&own::changing(own::RAISES), place)),
        step(Some(error), own::compute(&own::given("Throwable({0}, Opaque, Null)"), vec![Operand::text(class)])),
    ];
    let blocks = [after(raise, End::Throw(Operand::Register(error))), after(rest, end)];
    routine.blocks.extend(blocks);
}
