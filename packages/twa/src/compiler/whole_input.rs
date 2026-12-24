use super::Compiler;
use crate::ast::{Expr, Node};
use crate::types::Type;

impl Compiler<'_> {
    pub(super) fn follow_input(&mut self, expression: &Expr) {
        self.followed_inputs.insert(expression);
    }

    pub(super) fn assume_whole_input(&mut self, expression: &Expr, kind: &Type) {
        let is_followed = self.followed_inputs.remove(&std::ptr::from_ref(expression)) || matches!(expression.node, Node::Assign(..));
        if kind.is_input() && kind.values.is_some() && !is_followed {
            self.assume_unknown("the object of the input", &expression.at);
        }
    }
}
