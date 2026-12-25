use super::Bind;
use super::target::CONSTRUCTOR;
use crate::index::class::Class;
use crate::language;
use crate::late::{Base, Callee, ClassReference, Instruction, Late, LatePlace, Routine, Step};
use crate::rows::Relative;
use std::rc::Rc;
use twa_ir::graph::{Constant, End, Key, Link, Operand, Slot};

const FRAME_READERS: [&str; 2] = ["compact", "get_defined_vars"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Fills,
    Passes,
    Leaks,
}

impl Bind<'_> {
    pub(super) fn is_filled_field(&self, class: &str, field: &Key) -> bool {
        let (Ok(class), Key::Text(name)) = (self.index.class(class), field) else { return false };
        let property = std::str::from_utf8(name).ok().and_then(|name| class.instance_property(name));

        property.is_some_and(|property| !self.can_be_removed(property)) && self.way_of(&class, name) == Way::Fills
    }

    fn way_of(&self, class: &Class, name: &[u8]) -> Way {
        let Ok(constructor) = class.method(CONSTRUCTOR) else { return Way::Leaks };
        let Some(constructor) = constructor else { return Way::Passes };
        if self.is_of_library(class, CONSTRUCTOR) {
            return Way::Leaks;
        }
        if language::method(&constructor.declared_in, CONSTRUCTOR).is_some() {
            return Way::Passes;
        }
        let routine = &self.index.routine(constructor.function).routine;
        let of = |step: &Step| self.way_of_step(step, routine.receiver, name, &constructor.scope.parent);
        if let Some(way) = certain(routine).map(of).find(|way| *way != Way::Passes) {
            return way;
        }
        let is_quiet = routine.blocks.iter().flat_map(|block| &block.steps).all(|step| of(step) != Way::Leaks);

        if is_quiet { Way::Passes } else { Way::Leaks }
    }

    fn way_of_step(&self, step: &Step, this: Option<Slot>, name: &[u8], parent: &Option<Rc<str>>) -> Way {
        if let Instruction::Late(Late::Prepare(callee)) = &step.instruction {
            match callee {
                Callee::ClassMethod { class: ClassReference::Relative(Relative::Parent), name: method } if is_constructor(method) => {
                    let class = parent.as_ref().and_then(|parent| self.index.class(parent).ok());

                    return class.map_or(Way::Leaks, |class| self.way_of(&class, name));
                }
                Callee::Function(names) if names.iter().any(|name| FRAME_READERS.contains(&&**name)) => return Way::Leaks,
                Callee::ClassMethod { .. } | Callee::Above { .. } | Callee::ParentHook { .. } => return Way::Leaks,
                Callee::Function(_) | Callee::Value(_) | Callee::Method { .. } | Callee::New(_) => {}
            }
        }
        if matches!(&step.instruction, Instruction::Late(Late::Evaluate(..)) | Instruction::Unknown { .. }) {
            return Way::Leaks;
        }
        let is_this = |operand: &&Operand| matches!(operand, Operand::Slot(slot) if Some(*slot) == this);
        if step.instruction.operands().iter().any(is_this) {
            return Way::Leaks;
        }
        for place in step.instruction.places() {
            match (&place.base, &place.links[..]) {
                (Base::Late(LatePlace::NamedSlot(_)), _) => return Way::Leaks,
                (Base::Slot(slot), links) if Some(*slot) == this => match links {
                    [Link::Field(Operand::Constant(Constant::Text(own))), rest @ ..] if **own == *name => {
                        return if rest.is_empty() && matches!(step.instruction, Instruction::Store(..)) { Way::Fills } else { Way::Leaks };
                    }
                    [Link::Field(Operand::Constant(_)), ..] => {}
                    _ => return Way::Leaks,
                },
                _ => {}
            }
        }

        Way::Passes
    }
}

fn is_constructor(name: &Operand) -> bool {
    matches!(name, Operand::Constant(Constant::Text(name)) if name.eq_ignore_ascii_case(CONSTRUCTOR.as_bytes()))
}

fn certain(routine: &Routine) -> impl Iterator<Item = &Step> {
    let next = |block: &usize| match routine.blocks[*block].end {
        End::Jump(next) if next > *block => Some(next),
        _ => None,
    };

    std::iter::successors(Some(0), next).flat_map(|block| &routine.blocks[block].steps)
}
