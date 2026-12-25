use super::Builder;
use crate::language::{Mode, Operator};
use crate::late::{Instruction, Late};
use mago_syntax::cst::{Binary, BinaryOperator, Expression, UnaryPostfix, UnaryPostfixOperator, UnaryPrefix, UnaryPrefixOperator};
use twa_ir::graph::{BlockId, Line, Operand, Reach};

impl Builder<'_, '_> {
    pub fn binary(&mut self, binary: &Binary) -> Operand {
        let line = self.unit.line(binary);
        let operator = match binary.operator {
            BinaryOperator::NullCoalesce(_) => return self.coalesce(binary.lhs, binary.rhs, line),
            BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => return self.short_circuit(binary, true, line),
            BinaryOperator::Or(_) | BinaryOperator::LowOr(_) => return self.short_circuit(binary, false, line),
            BinaryOperator::Instanceof(_) => return self.instance_of(binary, line),
            BinaryOperator::GreaterThan(_) => return self.swapped(Operator::Less, binary, line),
            BinaryOperator::GreaterThanOrEqual(_) => return self.swapped(Operator::LessOrEqual, binary, line),
            BinaryOperator::Addition(_) => Operator::Add,
            BinaryOperator::Subtraction(_) => Operator::Subtract,
            BinaryOperator::Multiplication(_) => Operator::Multiply,
            BinaryOperator::Division(_) => Operator::Divide,
            BinaryOperator::Modulo(_) => Operator::Modulo,
            BinaryOperator::Exponentiation(_) => Operator::Power,
            BinaryOperator::BitwiseAnd(_) => Operator::And,
            BinaryOperator::BitwiseOr(_) => Operator::Or,
            BinaryOperator::BitwiseXor(_) => Operator::Xor,
            BinaryOperator::LeftShift(_) => Operator::ShiftLeft,
            BinaryOperator::RightShift(_) => Operator::ShiftRight,
            BinaryOperator::Equal(_) => Operator::Equal,
            BinaryOperator::NotEqual(_) | BinaryOperator::AngledNotEqual(_) => Operator::NotEqual,
            BinaryOperator::Identical(_) => Operator::Identical,
            BinaryOperator::NotIdentical(_) => Operator::NotIdentical,
            BinaryOperator::LessThan(_) => Operator::Less,
            BinaryOperator::LessThanOrEqual(_) => Operator::LessOrEqual,
            BinaryOperator::Spaceship(_) => Operator::Compare,
            BinaryOperator::StringConcat(_) => Operator::Concat,
            BinaryOperator::LowXor(_) => Operator::LogicalXor,
        };
        let left = self.expression(binary.lhs);
        let right = self.expression(binary.rhs);

        self.compute(operator, vec![left, right], line)
    }

    fn swapped(&mut self, operator: Operator, binary: &Binary, line: Line) -> Operand {
        let left = self.expression(binary.lhs);
        let right = self.expression(binary.rhs);

        self.compute(operator, vec![right, left], line)
    }

    pub fn test(&mut self, condition: &Expression, then: BlockId, otherwise: BlockId) {
        match condition {
            Expression::Parenthesized(inner) => self.test(inner.expression, then, otherwise),
            Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Not(_), operand }) => self.test(operand, otherwise, then),
            Expression::Binary(Binary { lhs, operator: BinaryOperator::And(_) | BinaryOperator::LowAnd(_), rhs }) => {
                let second = self.block();
                self.test(lhs, second, otherwise);
                self.start(second);
                self.test(rhs, then, otherwise);
            }
            Expression::Binary(Binary { lhs, operator: BinaryOperator::Or(_) | BinaryOperator::LowOr(_), rhs }) => {
                let second = self.block();
                self.test(lhs, then, second);
                self.start(second);
                self.test(rhs, then, otherwise);
            }
            _ => {
                let line = self.unit.line(condition);
                let value = self.expression(condition);
                let truth = self.truth(value, line);
                self.branch(truth, then, otherwise, line);
            }
        }
    }

    fn short_circuit(&mut self, binary: &Binary, is_and: bool, line: Line) -> Operand {
        let (second, end, result) = (self.block(), self.block(), self.register());
        let left = self.expression(binary.lhs);
        self.emit_into(result, Instruction::Compute(Operator::ToBool.row(), vec![left]), line);
        let (then, otherwise) = if is_and { (second, end) } else { (end, second) };
        self.branch(Operand::Register(result), then, otherwise, line);
        self.start(second);
        let right = self.expression(binary.rhs);
        self.emit_into(result, Instruction::Compute(Operator::ToBool.row(), vec![right]), line);
        self.jump_into(end, line);

        Operand::Register(result)
    }

    fn instance_of(&mut self, binary: &Binary, line: Line) -> Operand {
        let value = self.expression(binary.lhs);
        if matches!(value, Operand::Constant(_)) {
            return Operand::bool(false);
        }
        let class = self.whole_class_reference(binary.rhs);

        self.emit(Late::InstanceOf(value, vec![class]), line)
    }

    fn coalesce(&mut self, left: &Expression, right: &Expression, line: Line) -> Operand {
        let (absent, present, end, result) = (self.block(), self.block(), self.block(), self.register());
        let value = self.guarded_read(left, Mode::Quiet);
        let test = self.compute(Operator::IsNull, vec![value.clone()], line);
        self.branch(test, absent, present, line);
        self.start(present);
        self.copy_into(result, value, line);
        self.jump(end, line);
        self.start(absent);
        let value = self.expression(right);
        self.copy_into(result, value, line);
        self.jump_into(end, line);

        Operand::Register(result)
    }

    pub fn prefix(&mut self, unary: &UnaryPrefix) -> Operand {
        let line = self.unit.line(unary);
        let operator = match unary.operator {
            UnaryPrefixOperator::ErrorControl(_) => return self.silenced(unary.operand, line),
            UnaryPrefixOperator::Reference(_) => return self.unknown("UnaryPrefix", "a reference outside an assignment", Reach::Frame, line),
            UnaryPrefixOperator::PreIncrement(_) => return self.step(unary.operand, Operator::Increment, false, line),
            UnaryPrefixOperator::PreDecrement(_) => return self.step(unary.operand, Operator::Decrement, false, line),
            UnaryPrefixOperator::ArrayCast(..) => Operator::ToArray,
            UnaryPrefixOperator::BoolCast(..) | UnaryPrefixOperator::BooleanCast(..) => Operator::ToBool,
            UnaryPrefixOperator::DoubleCast(..) | UnaryPrefixOperator::FloatCast(..) => Operator::ToFloat,
            UnaryPrefixOperator::RealCast(..) => {
                self.unit.parse_error(line, "The (real) cast has been removed, use (float) instead");
                Operator::ToFloat
            }
            UnaryPrefixOperator::IntCast(..) | UnaryPrefixOperator::IntegerCast(..) => Operator::ToInt,
            UnaryPrefixOperator::ObjectCast(..) => Operator::ToObject,
            UnaryPrefixOperator::UnsetCast(..) => {
                self.unit.fatal(line, "The (unset) cast is no longer supported");
                Operator::ToNull
            }
            UnaryPrefixOperator::VoidCast(..) => Operator::ToNull,
            UnaryPrefixOperator::StringCast(..) | UnaryPrefixOperator::BinaryCast(..) => Operator::ToText,
            UnaryPrefixOperator::BitwiseNot(_) => Operator::Complement,
            UnaryPrefixOperator::Not(_) => Operator::Not,
            UnaryPrefixOperator::Plus(_) => Operator::Plus,
            UnaryPrefixOperator::Negation(_) => Operator::Negate,
        };
        let value = self.expression(unary.operand);

        self.compute(operator, vec![value], line)
    }

    fn silenced(&mut self, operand: &Expression, line: Line) -> Operand {
        let level = self.compute(Operator::Silence, vec![], line);
        let value = self.expression(operand);
        let value = self.frozen(value, line);
        self.compute(Operator::Restore, vec![level], line);

        value
    }

    pub fn postfix(&mut self, unary: &UnaryPostfix) -> Operand {
        let line = self.unit.line(unary);
        match unary.operator {
            UnaryPostfixOperator::PostIncrement(_) => self.step(unary.operand, Operator::Increment, true, line),
            UnaryPostfixOperator::PostDecrement(_) => self.step(unary.operand, Operator::Decrement, true, line),
        }
    }

    fn step(&mut self, operand: &Expression, operator: Operator, is_postfix: bool, line: Line) -> Operand {
        if !self.is_place(operand) {
            self.check_writable(operand, line);
        }
        let place = self.place(operand);
        let fixed = self.fixed(&place, line);
        let old = self.load(place, Mode::Step, line);
        let new = self.compute(operator, vec![old.clone()], line);
        let new = self.store(fixed, new, line);

        if is_postfix { old } else { new }
    }
}
