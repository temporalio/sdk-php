use super::Lowering;
use crate::ast::{Arm, Cast, Expr, Node, Operator};
use crate::callable_place;
use crate::callable_place::Caller;
use crate::callable_value::as_closure;
use mago_span::HasSpan;
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn binary(&self, binary: &cst::Binary) -> Node {
        use cst::BinaryOperator as Source;
        let operator = match &binary.operator {
            Source::Addition(_) => Operator::Add,
            Source::Subtraction(_) => Operator::Subtract,
            Source::Multiplication(_) => Operator::Multiply,
            Source::Division(_) => Operator::Divide,
            Source::Modulo(_) => Operator::Modulo,
            Source::Exponentiation(_) => Operator::Power,
            Source::BitwiseAnd(_) => Operator::BitAnd,
            Source::BitwiseOr(_) => Operator::BitOr,
            Source::BitwiseXor(_) => Operator::BitXor,
            Source::LeftShift(_) => Operator::ShiftLeft,
            Source::RightShift(_) => Operator::ShiftRight,
            Source::Spaceship(_) => Operator::Spaceship,
            Source::LowXor(_) => Operator::Xor,
            Source::StringConcat(_) => Operator::Concat,
            Source::NullCoalesce(_) => Operator::Coalesce,
            Source::Equal(_) => Operator::Equal,
            Source::NotEqual(_) | Source::AngledNotEqual(_) => Operator::NotEqual,
            Source::Identical(_) => Operator::Identical,
            Source::NotIdentical(_) => Operator::NotIdentical,
            Source::LessThan(_) => Operator::Less,
            Source::LessThanOrEqual(_) => Operator::LessOrEqual,
            Source::GreaterThan(_) => Operator::Greater,
            Source::GreaterThanOrEqual(_) => Operator::GreaterOrEqual,
            Source::And(_) | Source::LowAnd(_) => Operator::And,
            Source::Or(_) | Source::LowOr(_) => Operator::Or,
            Source::Instanceof(_) => {
                return match self.class_reference(binary.rhs) {
                    Some(class) => Node::InstanceOf(self.boxed(binary.lhs), class),
                    None => Node::Binary(Operator::InstanceOf, self.boxed(binary.lhs), self.boxed(binary.rhs)),
                };
            }
        };

        Node::Binary(operator, self.boxed(binary.lhs), self.boxed(binary.rhs))
    }

    pub(super) fn assignment(&self, assignment: &cst::Assignment) -> Node {
        use cst::AssignmentOperator as Source;
        let operator = match assignment.operator {
            Source::Assign(_) => {
                let (target, value) = (self.boxed(assignment.lhs), self.expression(assignment.rhs));
                let caller = callable_place::name(&target).and_then(|name| self.callers.borrow().get(&name).copied());
                let is_callable = caller.is_some_and(|caller| caller == Caller::OwnClass || !self.is_hidden(&value));
                return Node::Assign(target, Box::new(if is_callable { as_closure(value) } else { value }));
            }
            Source::Addition(_) => Operator::Add,
            Source::Subtraction(_) => Operator::Subtract,
            Source::Multiplication(_) => Operator::Multiply,
            Source::Division(_) => Operator::Divide,
            Source::Modulo(_) => Operator::Modulo,
            Source::Exponentiation(_) => Operator::Power,
            Source::BitwiseAnd(_) => Operator::BitAnd,
            Source::BitwiseOr(_) => Operator::BitOr,
            Source::BitwiseXor(_) => Operator::BitXor,
            Source::LeftShift(_) => Operator::ShiftLeft,
            Source::RightShift(_) => Operator::ShiftRight,
            Source::Concat(_) => Operator::Concat,
            Source::Coalesce(_) => Operator::Coalesce,
        };

        Node::Compound(operator, self.boxed(assignment.lhs), self.boxed(assignment.rhs))
    }

    pub(super) fn prefix(&self, unary: &cst::UnaryPrefix) -> Node {
        use cst::UnaryPrefixOperator as Source;
        match unary.operator {
            Source::Not(_) => Node::Not(self.boxed(unary.operand)),
            Source::Negation(_) => Node::Negate(self.boxed(unary.operand)),
            Source::BoolCast(..) | Source::BooleanCast(..) => Node::Cast(Cast::Bool, self.boxed(unary.operand)),
            Source::IntCast(..) | Source::IntegerCast(..) => Node::Cast(Cast::Int, self.boxed(unary.operand)),
            Source::StringCast(..) => Node::Cast(Cast::String, self.boxed(unary.operand)),
            Source::FloatCast(..) | Source::DoubleCast(..) => Node::Cast(Cast::Float, self.boxed(unary.operand)),
            Source::ArrayCast(..) => Node::Cast(Cast::Array, self.boxed(unary.operand)),
            Source::ObjectCast(..) => Node::Cast(Cast::Object, self.boxed(unary.operand)),
            Source::ErrorControl(_) => self.node(unary.operand),
            Source::Plus(_) => self.with_one(Operator::Multiply, self.expression(unary.operand)),
            Source::BitwiseNot(_) => {
                let operand = self.expression(unary.operand);
                self.with_one(Operator::Subtract, Expr { at: operand.at.clone(), node: Node::Negate(Box::new(operand)) })
            }
            Source::PreIncrement(_) => Node::Increment { target: self.boxed(unary.operand), step: 1, prefix: true },
            Source::PreDecrement(_) => Node::Increment { target: self.boxed(unary.operand), step: -1, prefix: true },
            Source::Reference(_) => Node::Unsupported("reference"),
            _ => Node::Unsupported("operator"),
        }
    }

    fn with_one(&self, operator: Operator, operand: Expr) -> Node {
        let one = Expr { at: operand.at.clone(), node: Node::Int(1) };

        Node::Binary(operator, Box::new(operand), Box::new(one))
    }

    pub(super) fn choice(&self, item: &cst::Match) -> Node {
        let mut arms = vec![];
        let mut default = None;
        for arm in item.arms.iter() {
            match arm {
                cst::MatchArm::Expression(arm) => arms.push(Arm { conditions: self.all(arm.conditions.iter()), body: self.expression(arm.expression) }),
                cst::MatchArm::Default(arm) => default = Some(self.boxed(arm.expression)),
            }
        }

        Node::Match { subject: self.boxed(item.expression), arms, default }
    }

    pub(super) fn kept(&self, value: &cst::Expression) -> (Expr, Expr) {
        let value_expression = self.expression(value);
        if is_repeatable(&value_expression) {
            return (value_expression.clone(), value_expression);
        }
        let read = Expr { at: value_expression.at.clone(), node: Node::Variable(format!("kept_{}", value.span().start.offset)) };
        let node = Node::Assign(Box::new(read.clone()), Box::new(value_expression));

        (Expr { at: read.at.clone(), node }, read)
    }
}

pub fn is_repeatable(value: &Expr) -> bool {
    !value.any(&mut |node| {
        !matches!(
            node,
            Node::Null
                | Node::Bool(_)
                | Node::Int(_)
                | Node::String(_)
                | Node::ClassConstant { .. }
                | Node::Variable(_)
                | Node::Property { .. }
                | Node::Index { key: Some(_), .. }
                | Node::Binary(..)
                | Node::Not(_)
                | Node::Negate(_)
                | Node::Array(_)
        )
    })
}
