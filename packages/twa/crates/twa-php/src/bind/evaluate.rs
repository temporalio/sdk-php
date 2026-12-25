use super::made::Made;
use super::{Bind, Steps};
use crate::index::unit::Unit;
use crate::rows::Inclusion;
use std::rc::Rc;
use twa_ir::graph::{Instruction, Operand, Reach};

impl Bind<'_> {
    pub(super) fn evaluate(&self, inclusion: Inclusion, path: &Operand, steps: &mut Steps<'_>) -> Operand {
        let unit = match self.included(inclusion, path, steps) {
            Ok(unit) => unit,
            Err(reason) => return steps.unknown(inclusion.name(), reason, Reach::Frame),
        };
        let is_once = matches!(inclusion, Inclusion::IncludeOnce | Inclusion::RequireOnce);
        let function = self.add(Made::File { main: unit.main, path: unit.path.clone(), is_once });

        steps.emit(Instruction::Call(Operand::Function(function), vec![]))
    }

    fn included(&self, inclusion: Inclusion, path: &Operand, steps: &Steps<'_>) -> Result<Rc<Unit>, String> {
        if inclusion == Inclusion::Eval {
            return Err("code from a text".into());
        }
        let path = steps.text(path).ok_or("a file with a path that is not known")?;
        let unit = self.index.file(&path).map_err(|missing| format!("the file {missing}"))?;
        let has_variables = self.index.routine(unit.main).routine.slots.iter().any(|name| !name.starts_with('#'));

        if has_variables { Err(format!("the file {path} that has variables")) } else { Ok(unit) }
    }
}
