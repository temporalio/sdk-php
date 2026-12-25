use super::constant::{Routine, Tree};
use twa_ir::effect::Writes;
use twa_ir::graph::{Base, Instruction, Name, Nothing, Operand, Place, Reach, Register, Slot, Step};
use twa_ir::questions::Touch;

pub struct Owner<'a> {
    pub name: &'a Name,
    pub slot: Option<Slot>,
    pub routine: Routine<'a>,
}

pub enum Use {
    Nothing,
    Read,
    Start(Tree),
    Write(Tree),
}

impl Owner<'_> {
    pub fn is_named(&self, step: &Step<Nothing>) -> bool {
        step.instruction.places().into_iter().any(|place| self.is_global(place))
    }

    pub fn variable(&self) -> Option<Slot> {
        let all: Vec<_> = self.routine.steps().filter_map(|(_, step)| bound(step)).collect();
        let (slot, _) = all.iter().find(|(_, register)| self.is_referred(*register))?;

        (all.iter().filter(|(other, _)| other == slot).count() == 1).then_some(*slot)
    }

    pub fn loaded(&self, step: &Step<Nothing>) -> Option<Register> {
        step.into.filter(|_| matches!(&step.instruction, Instruction::Load(place, _) if place.links.is_empty() && self.is_own(place)))
    }

    pub fn is_whole_write(&self, step: &Step<Nothing>) -> bool {
        matches!(&step.instruction, Instruction::Store(place, _) if place.links.is_empty() && self.is_own(place))
    }

    pub fn reads(&self, step: &Step<Nothing>) -> bool {
        self.is_given(step.instruction.operands()) || matches!(&step.instruction, Instruction::Load(place, _) if self.is_own(place))
    }

    pub fn is_given(&self, operands: Vec<&Operand>) -> bool {
        self.slot.is_some_and(|slot| operands.contains(&&Operand::Slot(slot)))
    }

    pub fn used(&self, step: &Step<Nothing>, touch: Option<&Touch>) -> Option<Use> {
        let is_variable = self.slot.is_some();
        let writes = || touch.and_then(|touch| touch.effect.as_ref()).is_some_and(|effect| effect.writes != Writes::Nothing);
        match &step.instruction {
            Instruction::Store(place, value) if is_variable && self.is_global(place) => Some(Use::Start(self.routine.tree(value)?)),
            Instruction::Store(place, value) if self.is_own(place) => self.routine.tree(value).filter(|_| place.links.is_empty()).map(Use::Write),
            Instruction::Bind(place, _) if is_variable && self.is_local(place) => Some(Use::Nothing),
            Instruction::Refer(place) if is_variable && self.is_global(place) => Some(Use::Nothing),
            Instruction::Refer(place) | Instruction::Bind(place, _) | Instruction::Unset(place) if self.is_own(place) => None,
            Instruction::Unknown { reach: Reach::Frame, .. } if is_variable => None,
            Instruction::Unknown { reach: Reach::Places(_, places), .. } if places.iter().any(|place| self.is_own(place)) => None,
            Instruction::Compute(_, operands) if self.is_given(operands.iter().collect()) && writes() => None,
            _ => Some(if self.reads(step) { Use::Read } else { Use::Nothing }),
        }
    }

    fn is_referred(&self, register: Register) -> bool {
        let definition = self.routine.definition(register);

        definition.is_some_and(|(_, step)| matches!(&step.instruction, Instruction::Refer(place) if self.is_global(place)))
    }

    fn is_global(&self, place: &Place<Nothing>) -> bool {
        matches!(&place.base, Base::Global(name) if name == self.name)
    }

    fn is_local(&self, place: &Place<Nothing>) -> bool {
        matches!(place.base, Base::Slot(slot) if self.slot == Some(slot))
    }

    fn is_own(&self, place: &Place<Nothing>) -> bool {
        if self.slot.is_some() { self.is_local(place) } else { self.is_global(place) }
    }
}

fn bound(step: &Step<Nothing>) -> Option<(Slot, Register)> {
    match &step.instruction {
        Instruction::Bind(Place { base: Base::Slot(slot), links }, Operand::Register(register)) if links.is_empty() => Some((*slot, *register)),
        _ => None,
    }
}
