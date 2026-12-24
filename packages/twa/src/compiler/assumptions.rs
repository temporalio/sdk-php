use super::accepts::{contradicts, hint_name};
use super::operators::symbol;
use super::{Compiler, OPAQUE, place, unsupported};
use crate::ast::{Argument, At, Expr, Hint, Node, Operator};
use crate::error::{Error, Result};
use crate::prelude::PRELUDE;
use crate::routine::Frame;
use crate::types::{Kind, Type};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(crate) fn opaque(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        self.operands(expressions, frame)?;
        for expression in expressions {
            self.leaks |= self.types.of(expression, &frame.environment)?.may_hold_known_object();
        }

        Ok(OPAQUE.into())
    }

    pub(super) fn accepts_unknown(&mut self, passed: &Type, name: &str, at: &At) -> Result<bool> {
        let is_data = passed.kind == Kind::Opaque && !self.types.is_unknown(passed)?;
        if is_data {
            self.assume_accepted(name, at);
        }

        Ok(is_data)
    }

    pub(super) fn assume_accepted(&mut self, name: &str, at: &At) {
        self.assume_safe(&format!("the value of the argument of {name}()"), &format!("{name}() accepts the value"), &format!("the call of {name}()"), at);
    }

    pub(super) fn takes_unknown_text(&mut self, operand: &Expr, frame: &Rc<Frame>) -> Result<bool> {
        let kind = self.types.of(operand, &frame.environment)?;
        let Some(class) = kind.class.as_ref().filter(|_| kind.is(&[Kind::Object, Kind::Opaque])) else {
            return Ok(false);
        };
        if self.types.is_passive_in(std::slice::from_ref(class), "__toString")? {
            self.assume_unknown(&format!("the text of the {class} object"), &operand.at);
            return Ok(true);
        }

        match self.project.is_own(class) {
            true => unsupported(&operand.at, format_args!("conversion of the type {} to a string", kind.kind)),
            false => Ok(false),
        }
    }

    pub(super) fn assumes_fit(&mut self, passed: &Type, hint: &Hint, value: &str, at: &At) -> Result<bool> {
        let accepts_null = !passed.nullable || self.accepts(hint, &Kind::Null.into(), "")? == Some(true);
        let Some(name) = hint_name(hint).filter(|_| passed.kind == Kind::Opaque && accepts_null && !contradicts(passed, hint)) else {
            return Ok(false);
        };
        let and_call = if value.contains(PRELUDE) { " and that the call raises no PHP error" } else { "" };
        let place = place(self.shown(at));
        self.assume_no_error(
            format!("The tool does not know the value of {value} in {place}. It assumes that the value fits the type {name}{and_call}."),
            format!("the value of {value} in {place} fits the type {name}{and_call}"),
        );

        Ok(true)
    }

    pub fn assume_unknown(&mut self, value: &str, at: &At) {
        self.assume(format!("The tool does not know {value} in {}. It takes the result as a value that the model does not know.", place(at)));
    }

    pub(super) fn assume_numbers(&mut self, symbol: &str, operands: &[&Expr], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if !self.has_unknown(operands.iter().copied(), frame)? {
            return Ok(());
        }
        for operand in operands {
            if !self.types.of(operand, &frame.environment)?.is_number() {
                let operator = format!("the operator {symbol}");
                self.assume_safe(&format!("the operands of {operator}"), "the operation raises no PHP error", &operator, at);
            }
        }

        Ok(())
    }

    pub(super) fn assume_library_call(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let sets_option = self.sets_option && name.starts_with("with");
        let given = arguments.iter().map(|argument| &argument.value).filter(|value| !sets_option || !matches!(value.node, Node::Float(_)));
        if self.has_unknown(given, frame)? {
            self.assume_call(&format!("the operands of the call {name}()"), name, at);
        }

        Ok(())
    }

    pub(super) fn assume(&mut self, assumption: String) {
        if !self.assumptions.contains(&assumption) {
            self.assumptions.push(assumption);
        }
    }

    pub(super) fn assume_call(&mut self, unknown: &str, name: &str, at: &At) {
        self.assume_safe(unknown, "the call raises no PHP error", &format!("the call of {name}()"), at);
    }

    pub(super) fn assume_safe(&mut self, unknown: &str, assumption: &str, code: &str, at: &At) {
        let place = place(self.shown(at));
        self.assume_no_error(
            format!("The tool does not know {unknown} in {place}. It assumes that {assumption}."),
            format!("{code} in {place} raises no PHP error"),
        );
    }

    pub(super) fn assume_no_error(&mut self, assumption: String, claim: String) {
        self.assume(assumption);
        let unproven = (self.block.clone(), claim);
        if !self.unproven.contains(&unproven) {
            self.unproven.push(unproven);
        }
    }

    pub(super) fn assume_array(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<()> {
        for argument in arguments {
            let Node::Unpack(list) = &argument.value.node else { continue };
            let kind = self.types.of(list, &frame.environment)?;
            if kind.kind == Kind::Opaque && kind.class.as_deref() != Some("array") {
                self.assume_safe("the value of the argument unpacking", "the value is an array", "the argument unpacking", &list.at);
            }
        }

        Ok(())
    }

    pub(super) fn assume_unknown_operation(&mut self, operator: Operator, left: &Expr, right: &Expr, frame: &Frame, at: &At) -> Result<()> {
        if self.types.knows(operator, left, right, &frame.environment)? {
            return Ok(());
        }
        let is_text = |operand: &Expr| Ok::<_, Error>(self.types.of(operand, &frame.environment)?.kind == Kind::String);
        let is_comparison = matches!(operator, Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual)
            || matches!(operator, Operator::Greater | Operator::GreaterOrEqual | Operator::Spaceship);
        if !is_comparison && (is_text(left)? || is_text(right)?) {
            self.assume_safe("the text", "the text is a number", &format!("the operator {}", symbol(operator)), at);
        }
        self.assume_unknown(&format!("the result of the operator {}", symbol(operator)), at);

        Ok(())
    }
}
