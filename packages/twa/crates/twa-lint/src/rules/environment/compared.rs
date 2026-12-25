use super::Source;
use crate::facts::{Facts, Goal, Start, Way, Zoned, construct, is_an_identity};
use twa_ir::effect::Read;
use twa_ir::graph::{Base, End, Instruction, Nothing, Step};
use twa_ir::questions::{At, Node, Touch};
use twa_temporal::sdk;

const NOW: &str = "Temporal\\Workflow::now";

pub struct Compared<'a> {
    pub facts: &'a Facts<'a>,
    pub source: &'a Source,
}

impl Goal for Compared<'_> {
    type State = Zoned;

    fn start(&self, _: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<Start<Zoned>> {
        let read = self.source.read;
        match &step.instruction {
            Instruction::Compute(row, _) if read == Read::TimeZone && &*row.name == NOW => Some(Start { state: Zoned::Moment, ..Start::certain(NOW) }),
            Instruction::Compute(row, _) if !is_an_identity(&row.name) => {
                let effect = touch?.effect.as_ref()?;
                let unknown = effect.can_read.contains(&read).then(|| self.source.unknown.into());
                let state = if read == Read::TimeZone { Zoned::of(row, effect) } else { Zoned::Value };

                effect.reads.contains(&read).then(|| Start { construct: construct(&row.name), unknown, state })
            }
            Instruction::Load(place, _) => match &place.base {
                Base::Global(name) if read == Read::Environment => self.facts.global_of_the_process(name).map(Start::certain),
                _ => None,
            },
            _ => None,
        }
    }

    fn way(&self, state: &Zoned, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Way<Zoned> {
        self.facts.way_of_a_date(*state, node, at, step, touch)
    }

    fn is_value(&self, state: &Zoned) -> bool {
        *state == Zoned::Value
    }

    fn is_reached_by_step(&self, node: &Node, at: At<'_>, step: &Step<Nothing>, _: Option<&Touch>) -> bool {
        let Instruction::Compute(row, operands) = &step.instruction else { return false };
        let Some(method) = sdk::method(&row.name) else { return false };
        let Some(compared) = method.compared else { return false };

        node.is_test() || compared.iter().filter_map(|position| operands.get(*position)).any(|operand| node.is_in(at.context, operand))
    }

    fn is_reached_by_result(&self, step: &Step<Nothing>) -> bool {
        matches!(&step.instruction, Instruction::Compute(row, _) if sdk::method(&row.name).is_some_and(|method| method.awaits))
    }

    fn is_reached_by_end(&self, node: &Node, at: At<'_>, end: &End) -> bool {
        let is_choice =
            || self.facts.touches.wait(at.context, at.place.block).is_some_and(|wait| !wait.is_of_routine && (node.is_test() || wait.sites.len() > 1));

        matches!(end, End::Suspend { .. }) && (node.is_test() || node.is_at_end(at.context, end)) && is_choice()
    }
}
