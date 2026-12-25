use super::expression_type::is_literal;
use super::{Compiler, Continuation};
use crate::ast::{Argument, Expr, Node};
use crate::error::Result;
use crate::php::Elements;
use crate::php::facts;
use crate::routine::Frame;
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

    pub(super) fn assumed(&self) -> [usize; 3] {
        [self.assumptions.len(), self.unproven.len(), self.library_calls.len()]
    }

    pub(super) fn forget_assumed(&mut self, [assumptions, unproven, library_calls]: [usize; 3]) {
        self.assumptions.truncate(assumptions);
        self.unproven.truncate(unproven);
        self.library_calls.truncate(library_calls);
    }
}

pub(crate) fn is_write(node: &Node) -> bool {
    match node {
        Node::Compound(..) | Node::Increment { .. } | Node::Assign(..) => true,
        Node::Function { name, fallback, .. } => {
            let name = fallback.as_deref().unwrap_or(name).to_ascii_lowercase();
            facts(&name).elements(1).is_some_and(Elements::changes_the_argument)
        }
        _ => false,
    }
}
