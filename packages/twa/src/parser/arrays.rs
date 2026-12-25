use super::Lowering;
use crate::ast::{Argument, Expr, Item, Node};
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn array<'b>(&self, elements: impl Iterator<Item = &'b cst::ArrayElement<'b>>) -> Node {
        let mut items = vec![];
        let mut segments = vec![];
        for element in elements {
            items.push(match element {
                cst::ArrayElement::KeyValue(item) => Some(Item { key: Some(self.expression(item.key)), value: self.expression(item.value) }),
                cst::ArrayElement::Value(item) => Some(Item { key: None, value: self.expression(item.value) }),
                cst::ArrayElement::Variadic(item) => {
                    let literal = Node::Array(std::mem::take(&mut items));
                    segments.push(Argument { name: None, value: Expr { at: self.at(item), node: literal } });
                    segments.push(Argument { name: None, value: self.expression(item.value) });
                    continue;
                }
                cst::ArrayElement::Missing(_) => None,
            });
        }
        if segments.is_empty() {
            return Node::Array(items);
        }
        let is_text = |key: &Option<Expr>| match key {
            None => true,
            Some(Expr { node: Node::String(key), .. }) => key.parse::<i64>().is_err(),
            Some(_) => false,
        };
        let literal_items = segments.iter().filter_map(|argument| match &argument.value.node {
            Node::Array(items) => Some(items),
            _ => None,
        });
        if literal_items.chain([&items]).flatten().flatten().any(|item| !is_text(&item.key)) {
            return Node::Unsupported("key that is not a text in an array with unpacking");
        }
        segments.push(Argument { name: None, value: Expr { at: segments[0].value.at.clone(), node: Node::Array(items) } });

        Node::Function { name: "array_merge".into(), fallback: None, arguments: segments }
    }
}
