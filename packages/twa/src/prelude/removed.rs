use super::{assigned, positional, prelude};
use crate::ast::{Argument, At, Expr, Item, Node};

pub(super) fn by_splice(array: &Expr, others: &[&Expr], at: &At) -> Node {
    let expression = |node: Node| Expr { at: at.clone(), node };
    let given = std::iter::once(array).chain(others.iter().copied());
    let is_given = |value: &&Expr| !matches!(value.node, Node::Null);
    let slice: Vec<Argument> = given.clone().take(3).filter(is_given).cloned().map(positional).collect();
    let removed = expression(Node::Function { name: "array_slice".into(), fallback: None, arguments: slice });
    let changed = assigned(array, rest(given.cloned().collect(), at), at);
    let pair = [removed, changed].map(|value| Some(Item { key: None, value }));

    Node::Index { array: Box::new(expression(Node::Array(pair.into()))), key: Some(Box::new(expression(Node::Int(0)))) }
}

pub(super) fn rest(mut given: Vec<Expr>, at: &At) -> Node {
    if given.len() == 2 {
        given.push(Expr { at: at.clone(), node: Node::Null });
    }

    prelude("array_splice", given)
}
