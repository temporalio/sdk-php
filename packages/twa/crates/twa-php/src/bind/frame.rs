use super::{Bind, Steps};
use crate::language::{Function, Mode, Operator};
use twa_ir::graph::{Argument, Constant, Instruction, Operand, Place, Reach};

const READERS: [&str; 3] = ["compact", "extract", "get_defined_vars"];
const READER: &str = READERS[0];

impl Bind<'_> {
    pub(super) fn frame(&self, function: Function, arguments: &[Argument], steps: &mut Steps<'_>) -> Option<Operand> {
        if !READERS.contains(&function.name()) {
            return None;
        }
        let items = if function.name() == READER { self.variables(arguments, steps) } else { None };

        Some(match items {
            Some(items) => steps.operator(Operator::Map, items),
            None => steps.unknown("Call", format!("the variables that {} takes", function.name()), Reach::Frame),
        })
    }

    fn variables(&self, arguments: &[Argument], steps: &mut Steps<'_>) -> Option<Vec<Operand>> {
        let source = self.source(steps.facts.function());
        if self.made(source).is_some() {
            return None;
        }
        let slots = self.index.routine(source).routine.slots.clone();
        let mut items = vec![];
        for argument in arguments {
            let Argument::Value(name) = argument else { return None };
            let name = steps.text(name)?;
            let slot = slots.iter().position(|slot| *slot == name)?;
            if steps.content(&Operand::Slot(slot)).has(&Constant::Absent) {
                return None;
            }
            items.extend([Operand::text(&*name), steps.emit(Instruction::Load(Place::slot(slot), Mode::Value.row()))]);
        }

        Some(items)
    }
}
