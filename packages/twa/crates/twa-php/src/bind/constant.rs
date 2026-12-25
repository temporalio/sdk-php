use super::global::Global;
use super::{Bind, Steps};
use crate::index::php;
use crate::index::value::Value;
use crate::language::Mode;
use twa_ir::graph::{Instruction, Name, Operand, Reach};

impl Bind<'_> {
    pub(super) fn constant(&self, names: &[Name], steps: &mut Steps<'_>) -> Operand {
        for name in names {
            if php::is_always_present(name) && php::is_of_machine(name) {
                return load(name, steps);
            }
            if let Some(constant) = php::constant(name) {
                return Operand::Constant(constant);
            }
            let values = self.index.global_constant(name);
            if let [value] = &values[..]
                && (value.obstacle().is_none() || matches!(value, Value::GlobalConstant(_)))
            {
                return self.literal(value, steps);
            }
            if !values.is_empty() || php::constant_content(name).is_some() {
                return load(name, steps);
            }
        }

        steps.unknown("ConstantAccess", format!("the constant {}", names[0]), Reach::Nothing)
    }

    pub(super) fn constant_start(&self, name: &str) -> Option<Vec<Value>> {
        let values = self.index.global_constant(name);

        values.iter().all(|value| matches!(value, Value::Constant(_))).then_some(values)
    }
}

fn load(name: &Name, steps: &mut Steps<'_>) -> Operand {
    steps.emit(Instruction::Load(Global::Constant(name.clone()).place(), Mode::Value.row()))
}
