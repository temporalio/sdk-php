use super::access::Action;
use super::reach::Reached;
use super::target::{Target, functions};
use super::{Bind, Steps};
use crate::language::Mode;
use crate::late::{Callee, Given};
use twa_ir::graph::{FunctionId, Instruction, Name, Operand, Parameter, Passing};
use twa_ir::values::Language;

enum Way {
    Value,
    Written,
    Cell,
}

impl Bind<'_> {
    pub(super) fn give(&self, given: &Given, steps: &mut Steps<'_>) -> Operand {
        let way = self.way(&given.callee, given.position, given.name.as_ref(), steps);
        let action = match way {
            Way::Value => Action::Read(Mode::Value),
            Way::Written => Action::Read(Mode::Quiet),
            Way::Cell => Action::Refer,
        };
        let reached = match self.reach(&given.place, action, false, steps) {
            Ok(Reached { through: Some(through), .. }) => {
                let mode = if matches!(way, Way::Written) { Mode::Quiet } else { Mode::Value };

                return self.read_through(through, &mode.row(), steps);
            }
            Ok(reached) => reached,
            Err(refused) => return refused.unknown(steps),
        };

        match way {
            Way::Value => reached.load(&Mode::Value.row(), steps),
            Way::Written => reached.load(&Mode::Quiet.row(), steps),
            Way::Cell => steps.emit(Instruction::Refer(reached.place)),
        }
    }

    fn way(&self, callee: &Callee, position: usize, name: Option<&Name>, steps: &mut Steps<'_>) -> Way {
        let is_shared = match self.target(callee, steps) {
            Target::Native { function, .. } => {
                let mut parameters = function.parameters().iter().enumerate();
                let is_own = |index: usize, own: &str| name.map_or(index == position, |name| own == &**name);

                return if parameters.any(|(index, own)| own.is_written && is_own(index, own.name)) { Way::Written } else { Way::Value };
            }
            Target::Methods { targets, .. } => targets.into_iter().any(|(_, function)| self.shares(function, position, name)),
            Target::Value(value) => functions(&steps.content(&value)).into_iter().any(|function| self.shares(function, position, name)),
            Target::Object { constructor, .. } => constructor.is_some_and(|function| self.shares(function, position, name)),
            Target::Library { .. } | Target::LibraryFunction(_) | Target::ObjectOfAbsent { .. } | Target::NoObject { .. } | Target::Unknown(_) => false,
        };

        if is_shared { Way::Cell } else { Way::Value }
    }

    fn shares(&self, function: FunctionId, position: usize, name: Option<&Name>) -> bool {
        let routine = self.routine(function);
        let is_own = |(index, parameter): &(usize, &Parameter)| match name {
            Some(name) => routine.slots[parameter.slot] == *name || parameter.is_variadic,
            None => *index == position || parameter.is_variadic && *index < position,
        };

        routine.parameters.iter().enumerate().find(is_own).is_some_and(|(_, parameter)| parameter.passing == Passing::Cell)
    }
}
