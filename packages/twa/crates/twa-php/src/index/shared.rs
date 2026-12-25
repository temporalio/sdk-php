use super::Index;
use super::class::{Class, Property};
use super::unit::Unit;
use crate::declaration::ClassKind;
use crate::late::{Base, ClassReference, Instruction, LatePlace, Place};
use twa_ir::graph::{Constant, FunctionId, LateForm, Operand};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Whole,
    Part,
    Passed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Writer {
    pub routine: FunctionId,
    pub change: Change,
}

impl Index {
    pub fn has_writer(&self, class: &Class, name: &str) -> bool {
        self.writers(class, name).any(|writer| writer.change != Change::Passed)
    }

    pub fn writers(&self, class: &Class, name: &str) -> impl Iterator<Item = Writer> {
        let property = class.properties.get(name).cloned();
        let own = property.as_ref().and_then(|property| self.class(&property.declared_in).ok()).and_then(|class| self.unit_of(&class));
        let units = property.iter().flat_map(|_| self.outside().shared(name)).filter_map(|source| self.unit(source).ok());
        let units: Vec<_> = own.into_iter().chain(units).collect();

        units
            .into_iter()
            .zip(std::iter::repeat(property))
            .flat_map(|(unit, property)| property.map_or_else(Vec::new, |property| self.writers_in(&unit, &property)))
    }

    pub fn changes_a_part(&self, routine: FunctionId, variable: &str) -> bool {
        let routine = &self.routine(routine).routine;
        let is_own = |place: &Place| matches!(place.base, Base::Slot(slot) if *routine.slots[slot] == *variable);
        let mut steps = routine.blocks.iter().flat_map(|block| &block.steps);

        steps.any(|step| changes(&step.instruction).any(|(place, _)| is_own(place) && !place.links.is_empty()))
    }

    fn writers_in(&self, unit: &Unit, property: &Property) -> Vec<Writer> {
        let routines = unit.routines.clone().map(FunctionId);

        routines.flat_map(|routine| self.changes_of(unit, routine, property).into_iter().map(move |change| Writer { routine, change })).collect()
    }

    fn changes_of(&self, unit: &Unit, routine: FunctionId, property: &Property) -> Vec<Change> {
        let function = self.routine(routine);
        let steps = function.routine.blocks.iter().flat_map(|block| &block.steps);
        let is_owner = |class: &ClassReference| self.is_owner(unit, routine, class, property);
        let is_own = |place: &Place| named(place).is_some_and(|(class, name)| *name == *property.name.as_bytes() && is_owner(class));

        steps.flat_map(|step| changes(&step.instruction)).filter(|(place, _)| is_own(place)).map(|(_, change)| change).collect()
    }

    fn is_owner(&self, unit: &Unit, routine: FunctionId, class: &ClassReference, property: &Property) -> bool {
        let is_own =
            |class: &str| self.class(class).is_ok_and(|class| class.properties.get(&property.name).is_some_and(|own| own.declared_in == property.declared_in));

        match class {
            ClassReference::Named(class) => is_own(class),
            ClassReference::Relative(_) => {
                let user = unit.classes.iter().find(|class| class.methods.contains(&routine));

                user.is_none_or(|class| class.kind == ClassKind::Trait || is_own(&class.name))
            }
            ClassReference::Value(_) => true,
        }
    }
}

fn changes(instruction: &Instruction) -> impl Iterator<Item = (&Place, Change)> {
    let (places, change) = match instruction {
        Instruction::Store(place, _) if place.links.is_empty() => (vec![place], Change::Whole),
        Instruction::Store(place, _) | Instruction::Bind(place, _) | Instruction::Refer(place) => (vec![place], Change::Part),
        Instruction::Late(late) => (late.places(), Change::Passed),
        _ => (vec![], Change::Passed),
    };

    places.into_iter().map(move |place| (place, change))
}

fn named(place: &Place) -> Option<(&ClassReference, &[u8])> {
    match &place.base {
        Base::Late(LatePlace::ClassField { class, name: Operand::Constant(Constant::Text(name)) }) => Some((class, &**name)),
        _ => None,
    }
}
