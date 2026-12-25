use super::global::Global;
use super::{Bind, Steps};
use crate::declaration::Declaration;
use crate::index::missing::Role;
use twa_ir::graph::{Instruction, Operand, Reach};

impl Bind<'_> {
    fn is_incomplete(&self, name: &str) -> bool {
        let roles = [Role::Parent, Role::Interface, Role::Trait];

        !self.index.class(name).is_ok_and(|class| roles.iter().all(|role| class.missing_ancestor(*role).is_none()))
    }

    pub(super) fn declare(&self, declaration: &Declaration, value: Option<&Operand>, steps: &mut Steps<'_>) -> Operand {
        match (declaration, value) {
            (Declaration::Constant(name), Some(value)) => steps.run(Instruction::Store(Global::Constant(name.clone()).place(), value.clone())),
            (Declaration::Class(class), _) if self.is_incomplete(&class.name) => {
                steps.unknown("Class", format!("the class {} without a known parent, interface or trait", class.name), Reach::Frame);
            }
            _ => {}
        }

        Operand::NULL
    }
}
