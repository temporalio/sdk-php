use super::expression_type::is_literal;
use super::guesses::Question;
use super::{Compiler, unsupported};
use crate::api::failures::{self, Asked, Read};
use crate::ast::{At, Expr, Node, Operator};
use crate::class_names::SUBCLASSES_NAMED;
use crate::error::{Error, Result};
use crate::project::short_name;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type, is_null_test};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn is_exactly(&mut self, expression: &Expr, class: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut value = self.expression(expression, frame)?;
        if self.types.of(expression, &frame.environment)?.nullable {
            let place = self.slot(frame, "failure");
            self.store(&place, &value, at)?;
            let (failed, read) = (self.next(frame, at), self.next(frame, at));
            self.branch(&format!("{} = Null", self.load(&place)), &failed, &read, &failed, at)?;
            self.type_error("Cannot use \"::class\" on null", frame, at)?;
            self.jump(&read, &read, at)?;
            value = self.load(&place);
        }
        if !self.project.decided_is_a(class, "Throwable")? {
            return Ok(tla::boolean(false).into());
        }

        let test = format!("({value}.class = {})", self.throwable(class)?);
        self.questions.exact_classes.insert(class.into());
        let text = format!("{}::class === {}::class", self.source_text(expression), short_name(class));
        failures::notice(self, &Asked { expression, failure: &value, text, answer: &test, read: Read::Kind }, frame)?;

        Ok(test)
    }

    pub(super) fn instance_of(&mut self, expression: &Expr, class: &str, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
        if kind.kind == Kind::Opaque {
            self.expression(expression, frame)?;
            let text = format!("{} instanceof {class}", self.operand_text(expression));
            return self.guess(&Question { text, parts: vec![expression], normal: None, lasts: true }, frame, &expression.at);
        }
        if self.may_be_an_instance(&kind, class)? {
            let value = self.expression(expression, frame)?;
            let text = format!("{} instanceof {class}", self.operand_text(expression));
            let answer = self.guess(&Question { text, parts: vec![expression], normal: None, lasts: true }, frame, &expression.at)?;
            return Ok(format!("({value} /= Null /\\ {answer})"));
        }
        if kind.kind != Kind::Throwable {
            let mut answers = vec![];
            match kind.kind {
                Kind::Int | Kind::String | Kind::Bool | Kind::Array | Kind::Null => answers.push(Some(false)),
                Kind::Enum => answers.push((kind.class.as_deref() == Some(class)).then_some(true)),
                Kind::Object => {
                    for candidate in kind.class.iter().chain(&kind.classes) {
                        let is_final = self.project.find(candidate)?.is_some_and(|found| found.is_final);
                        answers.push(if self.project.is_a(candidate, class)? { Some(true) } else { is_final.then_some(false) });
                    }
                }
                _ => answers.push(None),
            }
            let Some(Some(answer)) = answers.first().copied().filter(|first| answers.iter().all(|other| other == first)) else {
                return unsupported(&expression.at, format_args!("instanceof of the type {}", kind.kind));
            };
            let value = self.expression(expression, frame)?;
            return Ok(if answer && kind.nullable { format!("({value} /= Null)") } else { tla::boolean(answer).into() });
        }
        let value = self.expression(expression, frame)?;
        let test = format!("{value}.class \\in {}", self.subclasses(class));
        let test = if kind.nullable { format!("({value} /= Null /\\ {test})") } else { format!("({test})") };
        self.ask_class(class);
        let text = format!("{} instanceof {}", self.source_text(expression), short_name(class));
        failures::notice(self, &Asked { expression, failure: &value, text, answer: &test, read: Read::Kind }, frame)?;

        Ok(test)
    }

    fn may_be_an_instance(&self, kind: &Type, class: &str) -> Result<bool> {
        for candidate in kind.class.iter().chain(&kind.classes).filter(|_| kind.kind == Kind::Object) {
            if self.project.absent_link(candidate, class)?.is_some() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub(super) fn instance_of_named(&mut self, expression: &Expr, class: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let (kind, name) = (self.types.of(expression, &frame.environment)?, self.types.of(class, &frame.environment)?);
        if kind.kind != Kind::Throwable || name.kind != Kind::String || name.nullable {
            return unsupported(&class.at, "instanceof with a class name that is not constant");
        }
        self.names_classes = true;
        let values = self.operands(&[expression, class], frame)?;
        let test = format!("({} /= Null /\\ {}.class \\in {SUBCLASSES_NAMED}({}))", values[0], values[0], values[1]);
        self.questions.exact_classes.extend(failures::CLASSES.map(Into::into));
        let text = format!("{} instanceof {}", self.source_text(expression), self.source_text(class));
        failures::notice(self, &Asked { expression, failure: &values[0], text, answer: &test, read: Read::Kind }, frame)?;

        Ok(test)
    }
}

pub(super) fn comparison(operator: Operator, value: &str, constant: &str) -> Option<String> {
    Some(match operator {
        Operator::Identical => format!("KnownIdentical({value}, {constant})"),
        Operator::NotIdentical => format!("KnownNegation(KnownIdentical({value}, {constant}))"),
        Operator::Equal => format!("KnownEqual({value}, {constant})"),
        Operator::NotEqual => format!("KnownNegation(KnownEqual({value}, {constant}))"),
        Operator::Less => format!("KnownLess({value}, {constant})"),
        Operator::GreaterOrEqual => format!("KnownNegation(KnownLess({value}, {constant}))"),
        Operator::Greater => format!("KnownLess({constant}, {value})"),
        Operator::LessOrEqual => format!("KnownNegation(KnownLess({constant}, {value}))"),
        _ => return None,
    })
}

pub(crate) fn equal(left: &str, left_kind: &Type, right: &str, right_kind: &Type, at: &At) -> Result<String> {
    if is_null_test(left_kind, right_kind) {
        return Ok(format!("({left} = {right})"));
    }
    if left_kind.is_opaque() || right_kind.is_opaque() {
        return Err(Error::at(at, "The compared value is not known"));
    }
    if [left_kind, right_kind].iter().any(|kind| kind.kind == Kind::Mixed && kind.class.as_deref() == Some("float")) {
        return unsupported(at, "comparison of a float");
    }
    let is_error = |kind: &Type, other: &Type| kind.kind == Kind::Throwable && other.is(&[Kind::Throwable, Kind::Mixed]);
    if is_error(left_kind, right_kind) || is_error(right_kind, left_kind) {
        return unsupported(at, "comparison of exceptions");
    }
    let is_open = left_kind.is(&[Kind::Null, Kind::Mixed, Kind::Ambiguous]) || right_kind.is(&[Kind::Null, Kind::Mixed, Kind::Ambiguous]);
    let is_different = left_kind.kind != right_kind.kind && !is_open;

    Ok(match () {
        _ if is_different && left_kind.nullable && right_kind.nullable => format!("({left} = Null /\\ {right} = Null)"),
        _ if is_different => tla::boolean(false).into(),
        _ if left_kind.is(&[Kind::Mixed, Kind::Array, Kind::Ambiguous]) || right_kind.is(&[Kind::Mixed, Kind::Array, Kind::Ambiguous]) => {
            format!("Same({left}, {right})")
        }
        _ => format!("({left} = {right})"),
    })
}

fn is_plain_text(expression: &Expr) -> bool {
    matches!(&expression.node, Node::String(text) if !text.starts_with(|symbol: char| symbol.is_ascii_digit() || symbol.is_whitespace() || "+-.".contains(symbol)))
}

pub fn is_loosely_equal(left: &Expr, left_kind: &Type, right: &Expr, right_kind: &Type) -> bool {
    let is_same = left_kind.kind == right_kind.kind && !left_kind.nullable && !right_kind.nullable;
    let is_safe = left_kind.is(&[Kind::Int, Kind::Bool, Kind::Enum]) || left_kind.kind == Kind::String && (is_plain_text(left) || is_plain_text(right));

    is_same && is_safe
}

pub(super) fn is_constant(expression: &Expr) -> bool {
    match &expression.node {
        Node::Negate(value) => matches!(value.node, Node::Int(_)),
        node => is_literal(expression) || matches!(node, Node::ClassConstant { .. }),
    }
}
