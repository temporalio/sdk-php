use super::influence::{Goal, influence};
use super::{Asked, Found};
use crate::sdk;
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Instruction, Key, Nothing, Step};
use twa_ir::questions::{At, Node, Touch};

const IS_REPLAYING: &str = "Temporal\\Workflow::isReplaying";
const MESSAGE: &str = "Replay can change the workflow result or its actions.";

struct Replay {
    entries: Vec<ContextId>,
}

pub fn found(asked: &Asked) -> Vec<Found> {
    if !asked.bound.routines().any(|own| own.routine.blocks.iter().flat_map(|block| &block.steps).any(is_replaying)) {
        return vec![];
    }
    let entries = asked.entries();
    let found = influence(asked, &entries, &Replay { entries: entries.clone() }).into_iter();

    found.map(|((context, line, construct), unknown)| Found { unknown, ..Found::new(context, line, construct, "replay", MESSAGE) }).collect()
}

fn is_replaying(step: &Step<Nothing>) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if &*row.name == IS_REPLAYING)
}

fn is_action(step: &Step<Nothing>) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if sdk::method(&row.name).is_some_and(|method| method.form.is_operation()))
}

impl Goal for Replay {
    fn start(&self, _: At<'_>, step: &Step<Nothing>, _: Option<&Touch>) -> Option<String> {
        is_replaying(step).then(|| "Workflow::isReplaying()".into())
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        let is_used = node.is_test() || node.is_used(at.context, step);
        let is_kept = touch.and_then(|touch| touch.written.as_ref()).is_some_and(|reached| reached.cells.iter().any(|cell| cell.key != Some(Key::Content)));

        is_used && (is_action(step) || is_kept)
    }

    fn is_reached_by_result(&self, step: &Step<Nothing>) -> bool {
        is_action(step)
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        let is_action = matches!(end, End::Suspend { .. } | End::Throw(_)) && node.is_test();
        let is_result = matches!(end, End::Return(_)) && self.entries.contains(&at.context) && node.is_at_end(at.context, end);

        is_action || is_result
    }
}
