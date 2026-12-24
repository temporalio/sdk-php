use super::Lowering;
use super::source::variable;
use crate::ast::{Arm, Expr, Node};
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn dynamic(&self, selector: &Expr, call: impl Fn(&Expr) -> Option<Node>) -> Option<Node> {
        let values = self.known_values(selector)?;
        let mut arms = values.iter().map(|value| Some(Arm { conditions: vec![value.clone()], body: Expr { at: selector.at.clone(), node: call(value)? } }));
        if values.len() == 1 {
            return arms.next().flatten().map(|arm| arm.body.node);
        }
        let is_name = |value: &Expr| matches!(&value.node, Node::String(_)) || matches!(&value.node, Node::ClassConstant { .. });
        if !matches!(selector.node, Node::Variable(_)) || !values.iter().all(is_name) {
            return None;
        }

        Some(Node::Match { subject: Box::new(selector.clone()), arms: arms.collect::<Option<_>>()?, default: None })
    }

    pub(super) fn selected(&self, selector: &cst::ClassLikeMemberSelector, call: impl Fn(String) -> Node) -> Option<Node> {
        let selector = match selector {
            cst::ClassLikeMemberSelector::Variable(cst::Variable::Direct(item)) => Expr { at: self.at(item), node: Node::Variable(variable(item.name)) },
            cst::ClassLikeMemberSelector::Expression(item) => self.expression(item.expression),
            _ => return None,
        };

        self.dynamic(&selector, |name| match &name.node {
            Node::String(name) => Some(call(name.clone())),
            _ => None,
        })
    }

    pub(super) fn known_class(&self, expression: &cst::Expression) -> Option<String> {
        self.class_reference(expression).or_else(|| match &self.known_values(&self.expression(expression))?[..] {
            [class] => crate::prelude::class_name(class),
            _ => None,
        })
    }

    fn known_values(&self, expression: &Expr) -> Option<Vec<Expr>> {
        match &expression.node {
            Node::Variable(name) => {
                let values = self.named.borrow().get(name).cloned();
                self.has_unknown_name.set(self.has_unknown_name.get() || values.is_none());
                values
            }
            Node::ClassConstant { class, name } if class == "self" && name != "class" => {
                self.texts.borrow().get(name).filter(|value| matches!(value.node, Node::String(_))).cloned().map(|value| vec![value])
            }
            _ => crate::prelude::names(expression),
        }
    }
}
