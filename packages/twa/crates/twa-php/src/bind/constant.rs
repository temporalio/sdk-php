use super::global::Global;
use super::{Bind, Steps};
use crate::index::php;
use crate::index::value::Value;
use crate::language::Mode;
use twa_ir::graph::{Instruction, Name, Operand, Reach};

impl Bind<'_> {
    pub(super) fn constant(&self, names: &[Name], steps: &mut Steps<'_>) -> Operand {
        for name in names {
            if let Some(constant) = php::constant(name) {
                return Operand::Constant(constant);
            }
            let values = self.index.global_constant(name);
            if let [value] = &values[..]
                && value.obstacle().is_none()
            {
                return self.literal(value, steps);
            }
            if !values.is_empty() || php::constant_types(name).is_some() {
                return steps.emit(Instruction::Load(Global::Constant(name.clone()).place(), Mode::Value.row()));
            }
        }

        steps.unknown("ConstantAccess", format!("the constant {}", names[0]), Reach::Nothing)
    }

    pub(super) fn constant_start(&self, name: &str) -> Option<Vec<Value>> {
        let values = self.index.global_constant(name);

        values.iter().all(|value| matches!(value, Value::Constant(_))).then_some(values)
    }
}
