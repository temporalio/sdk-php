use super::assign::base;
use super::{Compiler, NULL, OPAQUE, WORKFLOW_OBJECT, unsupported};
use crate::ast::{At, Expr, Node, Parameter};
use crate::error::{Error, Result};
use crate::routine::{Frame, Link};
use crate::types::{Kind, Type, is_unknown_array};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn binding(name: &str, frame: &Rc<Frame>) -> Option<String> {
        if let Some(binding) = frame.bindings.borrow().get(name) {
            return Some(binding.clone());
        }
        let is_shared = name == "this" || frame.environment.function.refers(name);
        let parent = frame.parent.as_ref().filter(|_| frame.link == Link::Inline && is_shared && !frame.slots.borrow().contains_key(name))?;

        Self::binding(name, parent)
    }

    pub(super) fn read(&mut self, name: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if let Some(binding) = Self::binding(name, frame) {
            return Ok(binding);
        }
        if let Some(place) = self.place(name, frame) {
            return Ok(self.load(&place));
        }
        if name == "this" {
            return Ok(WORKFLOW_OBJECT.into());
        }
        if self.pure {
            return Err(Error::at(at, format!("The variable ${name} is not defined")));
        }
        let place = self.declare(name, frame);

        Ok(self.load(&place))
    }

    pub(super) fn write(&mut self, name: &str, value: String, frame: &Rc<Frame>, at: &At) -> Result<()> {
        if self.pure {
            if frame.environment.function.refers(name) {
                return unsupported(at, "effect in a condition");
            }
            frame.bindings.borrow_mut().insert(name.into(), value);
            return Ok(());
        }
        let place = self.declare(name, frame);

        self.store(&place, &value, at)
    }

    pub(super) fn unset(&mut self, value: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let Node::Index { array, key: Some(key) } = &value.node else {
            return unsupported(&value.at, "unset");
        };
        if matches!(base(array).node, Node::StaticProperty { .. } | Node::StaticVariable(_)) {
            let target = self.target(value, false, frame)?;
            return self.write_target(&target, NULL.into(), &Kind::Null.into(), frame);
        }
        if self.types.of(key, &frame.environment)?.is_opaque() {
            return unsupported(&value.at, "unset of an array element with a key that the model does not know");
        }
        let values = self.operands(&[array, key], frame)?;
        let kind = self.types.of(array, &frame.environment)?;
        if kind.kind == Kind::Opaque {
            if !is_unknown_array(&kind) {
                self.assume_safe("the type of the array of unset()", "the operation raises no PHP error", "unset()", &value.at);
            }
            return self.assign(array, OPAQUE.into(), &kind, frame);
        }
        self.shortened.get_or_insert_with(|| value.at.clone());

        self.assign(array, format!("Without({}, {})", values[0], self.key(key, &values[1], frame)?), &Type::list(None), frame)
    }

    pub(super) fn local(&mut self, text: &str, at: &At) -> Result<String> {
        let current = self.block.clone().unwrap_or_default();

        self.text_in(&current, text, at)
    }
}

pub(crate) fn into(parameter: &Parameter, captured: &[String]) -> String {
    if captured.contains(&parameter.name) { format!("{}_2", parameter.name) } else { parameter.name.clone() }
}
