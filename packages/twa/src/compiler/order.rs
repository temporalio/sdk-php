use super::expression_type::is_literal;
use super::{Compiler, Continuation, unsupported};
use crate::ast::{Argument, Expr, Node};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, is_relative};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(crate) fn operands(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<Vec<String>> {
        let mut last = 0;
        for (index, expression) in expressions.iter().enumerate() {
            if self.breaks(expression, frame) {
                last = index;
            }
        }

        let mut saved = vec![];
        let mut values = vec![];
        for (index, expression) in expressions.iter().enumerate() {
            let value = self.expression(expression, frame)?;
            if index < last && !is_literal(expression) {
                let place = self.slot(frame, "operand");
                self.store(&place, &value, &expression.at)?;
                saved.push((index, place));
            }
            values.push(value);
        }
        for (index, place) in saved {
            values[index] = self.load(&place);
        }

        Ok(values)
    }

    pub(crate) fn values(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<Vec<String>> {
        self.operands(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
    }

    pub(super) fn breaks(&mut self, expression: &Expr, frame: &Rc<Frame>) -> bool {
        if self.pure || is_literal(expression) {
            return false;
        }
        let assumed = self.assumed();
        let breaks = self.attempt(frame, &mut |compiler| compiler.expression(expression, frame)).is_none();
        self.forget_assumed(assumed);

        breaks
    }

    pub(super) fn changes(&mut self, expression: &Expr, frame: &Rc<Frame>) -> bool {
        expression.any(&mut |node| is_write(node)) || self.breaks(expression, frame)
    }

    pub(super) fn changes_target(&mut self, target: &Expr, frame: &Rc<Frame>) -> bool {
        match &target.node {
            Node::Property { owner, .. } => self.changes(owner, frame),
            Node::Index { array, key } => self.changes_target(array, frame) || key.as_ref().is_some_and(|key| self.changes(key, frame)),
            _ => self.changes(target, frame),
        }
    }

    pub(super) fn check_dropped(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let is_call = match &expression.node {
            Node::Method { owner, name, .. } => {
                let holder = self.types.of(owner, &frame.environment)?;
                let setter = match holder.class.as_deref() {
                    Some(class) => self.types.is_setter(class, name)?,
                    None => false,
                };
                holder.kind == Kind::Object && !setter
            }
            Node::StaticMethod { class, .. } => is_relative(class),
            _ => false,
        };
        if is_call && self.changes(expression, frame) {
            return self.expression(expression, frame).map(drop);
        }
        let is_change = match &expression.node {
            Node::Invoke { .. } | Node::Yield(_) | Node::YieldFrom(_) => self.changes(expression, frame),
            node => is_write(node),
        };
        if is_change {
            return unsupported(&expression.at, "change in a value that the model does not contain");
        }

        expression.children().into_iter().try_for_each(|child| self.check_dropped(child, frame))
    }

    pub(super) fn attempt(&mut self, frame: &Rc<Frame>, compile: Continuation<'_, 'a>) -> Option<String> {
        let pure = std::mem::replace(&mut self.pure, true);
        let bindings = frame.bindings.borrow().clone();
        let assumed = self.assumed();
        let result = compile(self).ok().filter(|_| *frame.bindings.borrow() == bindings);
        if result.is_none() {
            self.forget_assumed(assumed);
        }
        self.pure = pure;
        *frame.bindings.borrow_mut() = bindings;

        result
    }

    pub(super) fn assumed(&self) -> (usize, usize) {
        (self.assumptions.len(), self.unproven.len())
    }

    pub(super) fn forget_assumed(&mut self, (assumptions, unproven): (usize, usize)) {
        self.assumptions.truncate(assumptions);
        self.unproven.truncate(unproven);
    }
}

pub(crate) fn is_write(node: &Node) -> bool {
    match node {
        Node::Compound(..) | Node::Increment { .. } | Node::Assign(..) => true,
        Node::Function { name, fallback, .. } => {
            let name = fallback.as_deref().unwrap_or(name).to_ascii_lowercase();
            ["array_shift", "array_pop"].contains(&name.as_str())
        }
        _ => false,
    }
}
