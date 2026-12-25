use super::assign::Target;
use super::comparison::{comparison, equal, is_constant};
use super::expression_type::is_time;
use super::text::{concatenate, text};
use super::truth::mirrored;
use super::{Compiler, OPAQUE, unsupported};
use crate::ast::{At, Cast, Expr, Node, Operator};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn compound(&mut self, operator: Operator, target: &Expr, value: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        if self.changes_target(target, frame) {
            return unsupported(&target.at, "change in the target of an assignment");
        }
        let at = &target.at;
        let early = self.changes(value, frame);
        let resolved = self.target(target, early, frame)?;
        let result = match operator {
            Operator::Coalesce if self.types.of(target, &frame.environment)?.is_opaque() => self.coalesce(target, value, frame, at)?,
            Operator::Coalesce => {
                let current = match &resolved {
                    Target::Plain(expression) => self.quiet(expression, frame)?,
                    Target::Element(..) => {
                        self.check_quiet_element(target, frame)?;
                        self.read_target(&resolved, frame)?
                    }
                };
                self.otherwise(current, value, frame, at)?
            }
            _ => {
                let right = self.expression(value, frame)?;
                let left = self.read_target(&resolved, frame)?;
                if operator == Operator::Concat && kind.is_opaque() {
                    self.takes_unknown_text(value, frame)?;
                }
                let values = self.guarded(operator, target, value, vec![left, right], frame, at)?;
                if is_arithmetic(operator) {
                    self.assume_numbers(symbol(operator), &[target, value], frame, at)?;
                }
                if kind.is_opaque() {
                    self.assume_unknown_operation(operator, target, value, frame, at)?;
                    OPAQUE.into()
                } else {
                    self.operate(operator, target, value, values, frame, at)?
                }
            }
        };
        self.write_target(&resolved, result, kind, frame)?;

        self.read_target(&resolved, frame)
    }

    pub(super) fn cast(&mut self, cast: Cast, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
        if matches!(cast, Cast::String) && self.takes_unknown_text(expression, frame)? {
            return self.opaque(&[expression], frame);
        }
        let value = self.expression(expression, frame)?;
        if cast == Cast::Float {
            if !self.sets_option {
                self.assume_unknown("the float of the conversion", &expression.at);
            }
            return Ok(OPAQUE.into());
        }

        match cast {
            Cast::Array if kind.kind == Kind::Array => Ok(format!("Container({value})")),
            Cast::Array if kind.kind == Kind::Null => Ok(tla::sequence([])),
            Cast::Array if kind.is(&[Kind::Int, Kind::String, Kind::Bool]) => {
                let single = tla::sequence([tla::entry("0", &value)]);
                Ok(if kind.nullable { format!("(IF {value} = Null THEN <<>> ELSE {single})") } else { single })
            }
            Cast::Array if kind.kind != Kind::Opaque || self.types.is_unknown(&kind)? => {
                unsupported(&expression.at, format_args!("conversion of the type {} to an array", kind.kind))
            }
            Cast::Int if kind.kind == Kind::String && !self.types.converts_to_integer(expression, &frame.environment) => {
                self.assume_unknown("the integer of the conversion", &expression.at);
                Ok(OPAQUE.into())
            }
            _ if kind.is_opaque() => Ok(OPAQUE.into()),
            Cast::String => text(value, &kind, &expression.at),
            _ if cast == Cast::Object && kind.kind == Kind::Object => Ok(value),
            _ if cast == Cast::Object => {
                self.assume_unknown("the object of the conversion", &expression.at);
                Ok(OPAQUE.into())
            }
            _ if kind.is(&[Kind::Int, Kind::Bool, Kind::String, Kind::Null]) => {
                let number = match kind.kind {
                    Kind::Bool => format!("(IF {value} THEN 1 ELSE 0)"),
                    Kind::String => format!("ToInteger({value})"),
                    Kind::Null => "0".into(),
                    _ => value.clone(),
                };
                Ok(if kind.nullable { format!("(IF {value} = Null THEN 0 ELSE {number})") } else { number })
            }
            Cast::Int if kind.kind == Kind::Mixed => {
                self.assume_unknown("the integer of the conversion", &expression.at);
                Ok(OPAQUE.into())
            }
            _ => unsupported(&expression.at, format_args!("conversion of the type {} to an integer", kind.kind)),
        }
    }

    pub(super) fn binary(&mut self, operator: Operator, left: &Expr, right: &Expr, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let values = if matches!(left.node, Node::Variable(_)) {
            let right_value = self.expression(right, frame)?;
            vec![self.expression(left, frame)?, right_value]
        } else {
            self.operands(&[left, right], frame)?
        };
        let values = self.guarded(operator, left, right, values, frame, at)?;
        if kind.is_opaque() {
            if operator == Operator::Concat {
                self.takes_unknown_text(left, frame)?;
                self.takes_unknown_text(right, frame)?;
            }
            if is_arithmetic(operator) {
                self.assume_numbers(symbol(operator), &[left, right], frame, at)?;
            }
            self.assume_unknown_operation(operator, left, right, frame, at)?;
            let is_known = !values.iter().any(|value| value == OPAQUE);
            let normal = match (is_constant(left), is_constant(right)) {
                (_, true) if is_known => comparison(operator, &values[0], &values[1]),
                (true, _) if is_known => comparison(mirrored(operator), &values[1], &values[0]),
                _ => None,
            };
            return Ok(normal.unwrap_or(OPAQUE.into()));
        }

        self.operate(operator, left, right, values, frame, at)
    }

    pub(super) fn guarded(&mut self, operator: Operator, left: &Expr, right: &Expr, values: Vec<String>, frame: &Rc<Frame>, at: &At) -> Result<Vec<String>> {
        let (failure, class, message) = match operator {
            Operator::Divide => ("= 0", "DivisionByZeroError", "Division by zero"),
            Operator::Modulo => ("= 0", "DivisionByZeroError", "Modulo by zero"),
            Operator::ShiftLeft | Operator::ShiftRight => ("< 0", "ArithmeticError", "Bit shift by negative number"),
            _ => return Ok(values),
        };
        for operand in [left, right] {
            let kind = self.expression_type(operand, &frame.environment)?;
            if !kind.is(&[Kind::Int, Kind::Mixed, Kind::Opaque, Kind::String, Kind::Bool, Kind::Null]) {
                return unsupported(&operand.at, format_args!("operator {} for the type {}", symbol(operator), kind.kind));
            }
        }
        if operator == Operator::Divide {
            self.assume_unknown("the quotient", at);
        }
        let constant = self.project.evaluate(right, frame.environment.constant_scope(right)).ok().and_then(|value| value.as_i64());
        if constant.is_some_and(|number| number > 0 || number < 0 && failure == "= 0") {
            return Ok(values);
        }
        let divisor = self.expression_type(right, &frame.environment)?;
        if divisor.is_opaque() || divisor.kind == Kind::String || self.types.in_condition.get() && frame.environment.parent.is_some() {
            let correct = if failure == "= 0" { "the value is not zero" } else { "the value is not negative" };
            let operator = format!("the operator {}", symbol(operator));
            self.assume_safe(&format!("the right side of {operator}"), correct, &operator, at);
            return Ok(values);
        }
        if self.pure {
            return unsupported(at, format_args!("operator {} in a condition with a right side that is not constant", symbol(operator)));
        }
        let places = [self.slot(frame, "left"), self.slot(frame, "right")];
        for (place, value) in places.iter().zip(&values) {
            self.store(place, value, at)?;
        }
        let (failed, passed) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("Number({}) {failure}", self.load(&places[1])), &failed, &passed, &failed, at)?;
        self.raise(class, tla::string(message), frame, at)?;
        self.jump(&passed, &passed, at)?;

        Ok(places.iter().map(|place| self.load(place)).collect())
    }

    fn operate(&mut self, operator: Operator, left: &Expr, right: &Expr, mut values: Vec<String>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut kinds = [self.expression_type(left, &frame.environment)?, self.expression_type(right, &frame.environment)?];
        if kinds.iter().all(is_time) {
            if !matches!(operator, Operator::Identical | Operator::NotIdentical) {
                for value in &mut values {
                    value.push_str(".time");
                }
            }
            kinds = [Kind::Int.into(), Kind::Int.into()];
        }
        match operator {
            Operator::Concat => {
                let [first, second] = &kinds;
                return Ok(concatenate(&[text(values[0].clone(), first, &left.at)?, text(values[1].clone(), second, &right.at)?]));
            }
            Operator::Equal | Operator::NotEqual | Operator::Identical | Operator::NotIdentical => {
                let test = equal(&values[0], &kinds[0], &values[1], &kinds[1], at)?;
                let is_negated = matches!(operator, Operator::NotEqual | Operator::NotIdentical);
                return Ok(if is_negated { format!("~{test}") } else { test });
            }
            Operator::Divide | Operator::Coalesce | Operator::And | Operator::Or | Operator::Xor | Operator::InstanceOf => return unsupported(at, "operator"),
            _ => {}
        }
        let symbol = symbol(operator);
        for operand in &kinds {
            if !operand.is(&[Kind::Int, Kind::Mixed]) {
                return unsupported(at, format_args!("operator {symbol} for the type {}", operand.kind));
            }
        }

        let [first, second] = [&values[0], &values[1]];
        let checked = match operator {
            Operator::Add => "Plus",
            Operator::Subtract => "Minus",
            Operator::Multiply => "Times",
            Operator::Power => "Power",
            Operator::ShiftLeft => "ShiftLeft",
            Operator::Modulo => return Ok(format!("Remainder(Number({first}), Number({second}))")),
            Operator::BitAnd => return Ok(format!("BitAnd(Number({first}), Number({second}))")),
            Operator::BitOr => return Ok(format!("BitOr(Number({first}), Number({second}))")),
            Operator::BitXor => return Ok(format!("BitXor(Number({first}), Number({second}))")),
            Operator::ShiftRight => return Ok(format!("ShiftRight(Number({first}), Number({second}))")),
            Operator::Spaceship => return Ok(format!("Comparison(Rank({first}, {second}), Rank({second}, {first}))")),
            _ => return Ok(format!("(Rank({first}, {second}) {symbol} Rank({second}, {first}))")),
        };

        Ok(format!("{checked}(Number({first}), Number({second}), {})", range_message(at)))
    }

    pub(super) fn intdiv(&mut self, dividend: &str, divisor: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.pure {
            return unsupported(at, "intdiv() in a condition");
        }
        let (stored_dividend, stored_divisor) = (self.slot(frame, "dividend"), self.slot(frame, "divisor"));
        self.store(&stored_dividend, dividend, at)?;
        self.store(&stored_divisor, divisor, at)?;
        let (failed, divided) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{} = 0", self.load(&stored_divisor)), &failed, &divided, &failed, at)?;
        self.raise("DivisionByZeroError", tla::string("Division by zero"), frame, at)?;
        self.jump(&divided, &divided, at)?;
        let (dividend, divisor) = (self.load(&stored_dividend), self.load(&stored_divisor));
        let absolute = |value: &str| format!("(IF {value} < 0 THEN -{value} ELSE {value})");
        let quotient = format!("({} \\div {})", absolute(&dividend), absolute(&divisor));

        Ok(format!("(IF ({dividend} < 0) = ({divisor} < 0) THEN {quotient} ELSE -{quotient})"))
    }
}

fn is_arithmetic(operator: Operator) -> bool {
    use Operator::{Add, BitAnd, BitOr, BitXor, Divide, Modulo, Multiply, Power, ShiftLeft, ShiftRight, Subtract};

    matches!(operator, Add | Subtract | Multiply | Divide | Modulo | Power | BitAnd | BitOr | BitXor | ShiftLeft | ShiftRight)
}

pub(crate) fn range_message(at: &At) -> String {
    tla::string(&outside_the_range(at).to_string())
}

pub(crate) fn outside_the_range(at: &At) -> Error {
    Error::at(at, format!("The value of the expression is outside the integer range of the model, from -{0} to {0}", tla::LARGEST_INTEGER))
}

pub(super) fn symbol(operator: Operator) -> &'static str {
    match operator {
        Operator::Add => "+",
        Operator::Subtract => "-",
        Operator::Multiply => "*",
        Operator::Divide => "/",
        Operator::Modulo => "%",
        Operator::Power => "**",
        Operator::BitAnd => "&",
        Operator::BitOr => "|",
        Operator::BitXor => "^",
        Operator::ShiftLeft => "<<",
        Operator::ShiftRight => ">>",
        Operator::Spaceship => "<=>",
        Operator::InstanceOf => "instanceof",
        Operator::Xor => "xor",
        Operator::Concat => ".",
        Operator::Coalesce => "??",
        Operator::Equal => "==",
        Operator::NotEqual => "!=",
        Operator::Identical => "===",
        Operator::NotIdentical => "!==",
        Operator::Less => "<",
        Operator::LessOrEqual => "<=",
        Operator::Greater => ">",
        Operator::GreaterOrEqual => ">=",
        Operator::And => "&&",
        Operator::Or => "||",
    }
}
