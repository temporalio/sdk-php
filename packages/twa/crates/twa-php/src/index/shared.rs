use super::Index;
use super::class::{Class, Property};
use super::unit::Unit;
use crate::declaration::ClassKind;
use crate::late::{Base, ClassReference, Instruction, LatePlace};
use twa_ir::graph::{Constant, FunctionId, Operand};

impl Index {
    pub fn has_writer(&self, class: &Class, name: &str) -> bool {
        let Some(property) = class.properties.get(name) else { return false };
        let own = self.class(&property.declared_in).ok().and_then(|class| self.unit_of(&class));
        let units = self.outside().shared(name).filter_map(|source| self.unit(source).ok());

        own.into_iter().chain(units).any(|unit| self.writes(&unit, property))
    }

    fn writes(&self, unit: &Unit, property: &Property) -> bool {
        unit.routines.clone().map(FunctionId).any(|routine| {
            let is_owner = |class: &ClassReference| self.is_owner(unit, routine, class, property);

            self.routine(routine)
                .routine
                .blocks
                .iter()
                .flat_map(|block| &block.steps)
                .filter_map(|step| written(&step.instruction))
                .any(|(class, name)| *name == *property.name.as_bytes() && is_owner(class))
        })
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

fn written(instruction: &Instruction) -> Option<(&ClassReference, &[u8])> {
    let (Instruction::Store(place, _) | Instruction::Bind(place, _) | Instruction::Refer(place)) = instruction else { return None };

    match &place.base {
        Base::Late(LatePlace::ClassField { class, name: Operand::Constant(Constant::Text(name)) }) => Some((class, &**name)),
        _ => None,
    }
}
