use super::super::Builder;
use crate::declaration::Type;
use crate::language::Operator;
use twa_ir::graph::{Constant, End, FunctionId, Instruction, Line, Operand};

pub struct Known {
    kind: Type,
    value: &'static str,
    name: &'static str,
}

impl Known {
    fn new(kind: Type, value: &'static str, name: &'static str) -> Self {
        Self { kind, value, name }
    }

    fn fits(&self, hint: &Type) -> bool {
        match hint {
            Type::Mixed => true,
            Type::Bool => matches!(self.kind, Type::True | Type::False),
            Type::Iterable => self.kind == Type::Array,
            Type::Float => matches!(self.kind, Type::Float | Type::Int),
            Type::Nullable(inner) => self.kind == Type::Null || self.fits(inner),
            Type::Union(members) => members.iter().any(|member| self.fits(member)),
            hint => self.kind == *hint,
        }
    }
}

impl Builder<'_, '_> {
    fn known(&self, routine: FunctionId) -> Option<Known> {
        let function = self.unit.function(routine);
        let block = function.routine.blocks.first()?;
        let is_array = |step: &crate::late::Step| match &step.instruction {
            Instruction::Compute(row, operands) => Operator::of(row) == Some(Operator::Array) || operands.iter().all(is_constant),
            Instruction::Store(place, value) => is_constant(value) && place.operands().into_iter().all(is_constant),
            _ => false,
        };
        match &block.end {
            End::Return(Operand::Constant(constant)) if block.steps.is_empty() => Some(match constant {
                Constant::Null => Known::new(Type::Null, "null", "null"),
                Constant::Bool(true) => Known::new(Type::True, "true", "bool"),
                Constant::Bool(false) => Known::new(Type::False, "false", "bool"),
                Constant::Int(_) => Known::new(Type::Int, "int", "int"),
                Constant::Float(_) => Known::new(Type::Float, "float", "float"),
                Constant::Text(_) => Known::new(Type::Text, "string", "string"),
                _ => return None,
            }),
            End::Return(Operand::Register(_)) if matches!(&block.steps.first()?.instruction, Instruction::Compute(row, _) if Operator::of(row) == Some(Operator::Array)) => {
                block.steps.iter().all(is_array).then(|| Known::new(Type::Array, "array", "array"))
            }
            _ => None,
        }
    }

    fn unfit(&self, value: Option<FunctionId>, hint: Option<&Type>) -> Option<Known> {
        let hint = hint?;

        self.known(value?).filter(|known| !known.fits(hint))
    }

    pub fn check_parameter_default(&self, name: &str, value: Option<FunctionId>, hint: Option<&Type>, line: Line) {
        if let (Some(known), Some(hint)) = (self.unfit(value, hint), hint) {
            self.unit.fatal(line, format!("Cannot use {} as default value for parameter ${name} of type {hint}", known.name));
        }
    }

    pub fn check_property_default(&self, name: &str, value: Option<FunctionId>, hint: Option<&Type>, line: Line) {
        let (Some(known), Some(hint)) = (self.unfit(value, hint), hint) else { return };
        let message = if known.kind == Type::Null && !matches!(hint, Type::Intersection(_)) {
            let nullable = Type::Union(vec![hint.clone(), Type::Null]);

            format!("Default value for property of type {hint} may not be null. Use the nullable type {nullable} to allow null default value")
        } else {
            format!("Cannot use {} as default value for property {}::${name} of type {hint}", known.value, self.class_name())
        };
        self.unit.fatal(line, message);
    }

    pub fn check_constant_value(&self, name: &str, value: Option<FunctionId>, hint: Option<&Type>, line: Line) {
        if let (Some(known), Some(hint)) = (self.unfit(value, hint), hint) {
            self.unit.fatal(line, format!("Cannot use {} as value for class constant {}::{name} of type {hint}", known.name, self.class_name()));
        }
    }

    pub fn class_name(&self) -> &str {
        self.context.class.as_deref().map_or("", |class| class.split('\0').next().unwrap_or(class))
    }
}

fn is_constant(operand: &Operand) -> bool {
    matches!(operand, Operand::Constant(_) | Operand::Register(_))
}
