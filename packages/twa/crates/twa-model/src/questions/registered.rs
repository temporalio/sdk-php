use crate::sdk::{self, MessageKind};
use twa_ir::graph::{FunctionId, Instruction, Name, Nothing, Step};
use twa_ir::value::Atom;
use twa_ir::values::{BoundRoutine, CallSite, Observer, Spot, View};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Function(FunctionId),
    Object(Name),
}

#[derive(Debug, Default)]
pub struct Registered(pub Vec<(Spot, Target)>);

pub fn is_query(own: &BoundRoutine, call: CallSite) -> bool {
    match &own.routine.blocks[call.block].steps[call.step].instruction {
        Instruction::Compute(row, _) => sdk::method(&row.name).and_then(|method| method.handler).is_some_and(|handler| handler.kind == MessageKind::Query),
        _ => false,
    }
}

impl Observer for Registered {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        let Some(handler) = sdk::method(&row.name).and_then(|method| method.handler).filter(|handler| handler.name.is_some()) else { return };
        let target = |atom: &Atom| match atom {
            Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) => Some(Target::Function(*function)),
            Atom::Object(_, class) => Some(Target::Object(class.clone())),
            _ => None,
        };
        for operand in std::iter::once(handler.closure).chain(handler.validator).filter_map(|position| operands.get(position)) {
            self.0.extend(view.value(operand).content.atoms().iter().filter_map(target).map(|target| (spot, target)));
        }
    }
}
