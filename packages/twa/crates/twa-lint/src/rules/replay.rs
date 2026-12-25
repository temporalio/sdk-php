use crate::facts::{Facts, Goal, Start};
use crate::rule::{Definition, Found, Rule};
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Instruction, Key, Nothing, Step};
use twa_ir::questions::{At, Node, Touch};
use twa_temporal::sdk;

const IS_REPLAYING: &str = "Temporal\\Workflow::isReplaying";
const CONSTRUCT: &str = "Workflow::isReplaying()";

pub struct Replay;

struct Changed {
    entries: Vec<ContextId>,
}

impl Rule for Replay {
    fn definition(&self) -> Definition {
        Definition { code: "replay", reason: "replay", message: "Replay can change the workflow result or its actions.", covers_packages: true }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        if !facts.bound.routines().any(|own| own.routine.blocks.iter().flat_map(|block| &block.steps).any(is_replaying)) {
            return vec![];
        }
        let reached = facts.influence(&Changed { entries: facts.entries() }).into_iter();

        reached.map(|((context, line, construct), unknown)| Found { unknown, ..Found::in_code(context, line, construct) }).collect()
    }
}

fn is_replaying(step: &Step<Nothing>) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if &*row.name == IS_REPLAYING)
}

fn is_action(step: &Step<Nothing>) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if sdk::method(&row.name).is_some_and(|method| method.form == sdk::Form::Command))
}

impl Goal for Changed {
    type State = ();

    fn start(&self, _: At<'_>, step: &Step<Nothing>, _: Option<&Touch>) -> Option<Start<()>> {
        is_replaying(step).then(|| Start::certain(CONSTRUCT))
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
