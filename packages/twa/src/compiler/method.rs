use super::arguments::call_parts;
use super::{Compiler, OPAQUE, unsupported};
use crate::api::objects::{self, Receiver};
use crate::api::{self};
use crate::ast::{Argument, Expr};
use crate::error::Result;
use crate::project::{is_php_data, short_name};
use crate::receiver::Member;
use crate::routine::Frame;
use crate::tla;
use crate::types::{INPUT_METHODS, Kind, Type};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn method(&mut self, owner: &Expr, name: &str, arguments: &[Argument], expression: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        let holder = self.types.receiver(owner, &Member::Method(name), &frame.environment)?;
        if let Some(value) = api::info::read(self, expression, frame)? {
            return Ok(value);
        }
        if let Some(value) = api::stubs::get(self, owner, &holder, name, arguments, frame, at)? {
            return Ok(value);
        }
        if let Some(class) = &holder.class
            && self.types.is_setter(class, name)?
        {
            for argument in arguments {
                self.check_dropped(&argument.value, frame)?;
            }
            return self.expression(owner, frame);
        }
        if holder.kind == Kind::Null {
            self.expression(owner, frame)?;
            return self.raise("Error", tla::string(&format!("Call to a member function {name}() on null")), frame, at);
        }
        if holder.is_input() && INPUT_METHODS.contains(&name) {
            return self.input_part(owner, name, arguments, &holder, kind, frame);
        }
        if self.types.is_context(&holder) {
            self.expression(owner, frame)?;
            if name == "getHeader" {
                self.assume_unknown("the header of the workflow", at);
                return Ok(OPAQUE.into());
            }
            if name == "isReplaying" {
                self.assume_first_run(expression);
            }
            return self.workflow_method(name, arguments, kind, frame, at);
        }
        let (call, receiver) = (api::Call { at, name, arguments }, Receiver { owner, holder: &holder });
        if holder.is_opaque() {
            return self.opaque_method(&call, &receiver, kind, frame);
        }
        if holder.is_static() {
            self.expression(owner, frame)?;
        }
        if let Some(translate) = objects::translation(&holder) {
            return translate(self, &call, &receiver, kind, frame);
        }
        match (holder.kind, &holder.class) {
            (Kind::Object, Some(class)) if !self.project.is_own(class) && kind.is(&[Kind::Activity, Kind::Child]) => {
                self.passed_to_unknown_code(&call_parts(owner, arguments), frame)
            }
            (Kind::Enum, Some(class)) if !holder.nullable && self.project.method(class, name)?.is_some() => {
                let owner = self.expression(owner, frame)?;
                self.user_method(class, name, owner, arguments, frame, at)
            }
            (Kind::Object, Some(class)) => {
                let owner = self.receiver(owner, name, holder.nullable, frame, at)?;
                self.user_method(class, name, owner, arguments, frame, at)
            }
            _ if self.types.has_unknown_result(&holder, name)? => {
                self.assume_unknown(&format!("the result of {name}()"), at);
                self.passed_to_unknown_code(&call_parts(owner, arguments), frame)
            }
            _ => unsupported(at, format_args!("method {name}() of the type {}", holder.kind)),
        }
    }

    fn opaque_method(&mut self, call: &api::Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let &api::Call { at, name, arguments } = call;
        let &Receiver { owner, holder } = receiver;
        if self.types.is_unknown(holder)? || holder.class.as_deref() == Some("mixed") {
            return Err(self.unknown_call(at, owner, frame)?);
        }
        if let Some(class) = holder.class.as_ref().filter(|class| self.project.is_own(class))
            && !self.types.is_passive_in(std::slice::from_ref(class), name)?
        {
            return unsupported(at, format_args!("call of {class}::{name}() on an object that the model does not know"));
        }
        if let Some(class) = holder.class.as_ref().filter(|class| is_php_data(class) && kind.is_untyped()) {
            self.passed_to_unknown_code(&[owner], frame)?;
            return self.foreign_call(&format!("{}->{name}", short_name(class)), class, arguments, frame, at);
        }
        if holder.class.as_ref().is_some_and(|class| !self.project.is_own(class)) {
            self.assume_library_call(name, arguments, frame, at)?;
        }
        self.passed_to_unknown_code(&call_parts(owner, arguments), frame)
    }
}
