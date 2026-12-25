use super::influence::{Goal, influence};
use super::{Asked, Found, Globals, effects};
use crate::sdk;
use twa_ir::effect::Read;
use twa_ir::graph::{Base, End, Instruction, Nothing, Step};
use twa_ir::questions::{At, Node, Touch};

struct Compared<'a> {
    asked: &'a Asked,
    globals: Globals<'a>,
}

pub fn found(asked: &Asked, globals: Globals<'_>) -> Vec<Found> {
    let found = influence(asked, &asked.entries(), &Compared { asked, globals }).into_iter();

    found.filter_map(|((context, line, construct), unknown)| Some(Found { unknown, ..effects::of(context, line, construct, Read::Environment)? })).collect()
}

impl Goal for Compared<'_> {
    fn start(&self, _: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<String> {
        match &step.instruction {
            Instruction::Compute(row, _) => {
                let effect = touch?.effect.as_ref()?;

                effect.reads.contains(&Read::Environment).then(|| effects::construct(&row.name))
            }
            Instruction::Load(place, _) => match &place.base {
                Base::Global(name) => (self.globals)(name).filter(|(_, read)| *read == Some(Read::Environment)).map(|(construct, _)| construct),
                _ => None,
            },
            _ => None,
        }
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
            || self.asked.touches.wait(at.context, at.place.block).is_some_and(|wait| !wait.is_of_routine && (node.is_test() || wait.sites.len() > 1));

        matches!(end, End::Suspend { .. }) && (node.is_test() || node.is_at_end(at.context, end)) && is_choice()
    }
}
