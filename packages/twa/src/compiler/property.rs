use super::{Compiler, OPAQUE, unsupported};
use crate::api::{self};
use crate::ast::{At, Expr, Node};
use crate::error::{Action, Error, Result};
use crate::null_read::not_null;
use crate::receiver::Member;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn property(&mut self, owner: &Expr, name: &str, nullsafe: bool, kind: &Type, quiet: bool, frame: &Rc<Frame>) -> Result<String> {
        if !nullsafe && let Some(read) = self.types.hooked_read(&owner.at, owner, name, &frame.environment)? {
            return self.expression(&read, frame);
        }
        let holder = self.types.receiver(owner, &Member::Property(name), &frame.environment)?;
        if let Some(name) = api::info::type_name(self, &holder, name)? {
            self.expression(owner, frame)?;
            return Ok(tla::string(&name));
        }
        if holder.is_opaque() {
            return self.opaque(&[owner], frame);
        }
        if holder.kind == Kind::Throwable && !kind.is_opaque() {
            return Ok(format!("{}.{}", self.expression(owner, frame)?, tla::identifier(name)));
        }
        if holder.kind == Kind::Promise {
            self.assume_unknown(&format!("the value of the property ${name} of a promise"), &owner.at);
            return self.opaque(&[owner], frame);
        }
        if nullsafe && holder.kind == Kind::Null {
            return self.expression(owner, frame);
        }
        if holder.kind == Kind::Enum {
            let value = self.expression(owner, frame)?;
            return match nullsafe {
                true => Ok(format!("(IF {value} = Null THEN Null ELSE Get({value}, {}))", tla::key(name))),
                false if holder.nullable => Ok(not_null(&value, &format!("Get({value}, {})", tla::key(name)), &owner.at)),
                false => Ok(format!("Get({value}, {})", tla::key(name))),
            };
        }
        for class in holder.class.iter().chain(&holder.classes) {
            if let Some((unset, _, shape)) = self.unset.iter().find(|(other, field, _)| field == name && self.related(other, class)) {
                let reason = format!("Unsupported read of the property {unset}::${name} that the JSON value does not set");
                return Err(Error::refused(&owner.at, reason, &Action::Give(shape)));
            }
            self.read.push((class.clone(), name.into(), owner.at.clone()));
            self.types.reads.note(name);
        }
        let mut id = if holder.classes.is_empty() { self.object(owner, frame)? } else { self.expression(owner, frame)? };
        let field = tla::identifier(name);
        let mut value = format!("{}.heap[{id}.object].{field}", self.state());
        let mut declarings = vec![];
        for class in holder.class.iter().chain(&holder.classes) {
            if let Some(declaring) = self.uninitialized(class, name, frame)?
                && !declarings.contains(&declaring)
            {
                declarings.push(declaring);
            }
        }
        let declaring = match declarings.as_slice() {
            [] => None,
            [declaring] => Some(declaring.clone()),
            _ => {
                return unsupported(
                    &owner.at,
                    format_args!("read of the typed property ${name} without a default value that {} declare", declarings.join(" and ")),
                );
            }
        };
        if let Some(declaring) = declaring {
            if quiet {
                value = format!("Initialized({value})");
            } else {
                if self.pure && !self.is_initialized_in_condition(owner, name, frame)? {
                    return unsupported(&owner.at, "read of a typed property without a default value in a condition");
                }
                if !self.pure {
                    id = self.check_initialized(id, &declaring, name, frame, &owner.at)?;
                    value = format!("{}.heap[{id}.object].{field}", self.state());
                }
            }
        }

        Ok(match nullsafe {
            true if kind.is_opaque() => OPAQUE.into(),
            true => format!("(IF {id} = Null THEN Null ELSE {value})"),
            false => value,
        })
    }

    pub(super) fn static_value(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let kind = self.types.of(expression, &frame.environment)?;
        match &expression.node {
            Node::Variable(_) => Ok(()),
            Node::Property { owner, .. } => self.operands(&[owner], frame).map(drop),
            Node::Method { owner, name, arguments } => self.method(owner, name, arguments, expression, &kind, frame).map(drop),
            Node::StaticMethod { class, name, arguments } => self.static_method(class, name, arguments, expression, &kind, frame).map(drop),
            _ => self.operands(&expression.children(), frame).map(drop),
        }
    }

    pub(super) fn object(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
        if kind.kind != Kind::Object || kind.class.is_none() {
            return unsupported(&expression.at, format_args!("object of the type {}", kind.kind));
        }

        self.expression(expression, frame)
    }

    pub(super) fn receiver(&mut self, owner: &Expr, name: &str, is_nullable: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let object = self.object(owner, frame)?;
        if !is_nullable || self.block.is_none() {
            return Ok(object);
        }

        self.check_value(&object, |_, object| format!("{object} = Null"), &format!("Call to a member function {name}() on null"), frame, at)
    }
}
