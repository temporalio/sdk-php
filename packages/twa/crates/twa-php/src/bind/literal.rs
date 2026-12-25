use super::cases::WRONG_CASES;
use super::{Bind, Steps};
use crate::index::value::Value;
use crate::language::Operator;
use crate::late::{Called, Callee, ClassReference};
use twa_ir::graph::{Argument, Constant, Creation, Instruction, Key, Name, Operand, Reach};

impl Bind<'_> {
    pub(super) fn literal(&self, value: &Value, steps: &mut Steps<'_>) -> Operand {
        match value {
            Value::Constant(constant) => Operand::Constant(constant.clone()),
            Value::Array(items) if items.is_empty() => steps.operator(Operator::Array, vec![]),
            Value::Array(items) => {
                let mut pairs = vec![];
                for (key, item) in items {
                    let key = match key {
                        Key::Int(number) => Operand::int(*number),
                        Key::Text(text) => Operand::Constant(Constant::Text(text.clone())),
                        Key::Content => Operand::NULL,
                    };
                    pairs.extend([key, self.literal(item, steps)]);
                }

                steps.operator(Operator::Map, pairs)
            }
            Value::Case { class, .. } if self.index.class(class).is_ok_and(|class| self.has_wrong_cases(&class)) => {
                steps.unknown("ClassConstantAccess", WRONG_CASES, Reach::Nothing)
            }
            Value::Case { class, name } => steps.emit(Instruction::Call(self.case(class, name), vec![])),
            Value::Object { class, arguments } => self.literal_object(class, arguments, steps),
            Value::Closure(function) => steps.emit(Instruction::New(Creation::Closure { function: *function, captures: vec![] })),
            Value::GlobalConstant(names) => self.constant(names, steps),
            Value::Missing(_) | Value::Unknown(_) => steps.unknown("ConstantAccess", "a constant without a known value", Reach::Nothing),
        }
    }

    fn literal_object(&self, class: &Name, arguments: &[(Option<Name>, Value)], steps: &mut Steps<'_>) -> Operand {
        let mut given = vec![];
        for (name, value) in arguments {
            let value = self.literal(value, steps);
            given.push(match name {
                Some(name) => Argument::Named(name.clone(), value),
                None => Argument::Value(value),
            });
        }

        self.call(&Called { callee: Callee::New(ClassReference::Named(class.clone())), arguments: given, places: vec![], fixed: vec![], is_weak: false }, steps)
    }
}
