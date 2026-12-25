use crate::ast::{Expr, Kind, Node, Parameter, Statement};
use std::collections::HashMap;

pub(super) fn unpacked_lists(body: &[Statement], parameters: &[Parameter]) -> HashMap<String, usize> {
    let mut lists = HashMap::new();
    for (index, statement) in body.iter().enumerate() {
        let Kind::Expression(Expr { node: Node::Assign(target, value), .. }) = &statement.kind else { continue };
        let (Node::Variable(name), Node::Array(items)) = (&target.node, &value.node) else { continue };
        if parameters.iter().any(|parameter| &parameter.name == name) || items.iter().any(|item| item.as_ref().is_none_or(|item| item.key.is_some())) {
            continue;
        }
        let (before, after) = (uses(&body[..index], name), uses(&body[index..], name));
        if before == (0, 0, false) && after.1 > 0 && after.0 == after.1 + 1 && !after.2 {
            lists.insert(name.clone(), items.len());
        }
    }

    lists
}

pub(super) fn uses(body: &[Statement], name: &str) -> (usize, usize, bool) {
    let (mut mentions, mut unpacks, mut changed) = (0, 0, false);
    let is_name = |expression: &Expr| matches!(&expression.node, Node::Variable(other) if other == name);
    for statement in body {
        statement.walk(&mut |statement| {
            match &statement.kind {
                Kind::Foreach { key, value, .. } => {
                    changed |= key.iter().chain([&**value]).any(|target| target.any(&mut |node| matches!(node, Node::Variable(other) if other == name)))
                }
                Kind::Try { catches, .. } => changed |= catches.iter().any(|catch| catch.variable.as_deref() == Some(name)),
                Kind::Unsupported(_) => changed = true,
                _ => {}
            }
            for expression in statement.expressions() {
                expression.walk(&mut |expression| match &expression.node {
                    Node::Variable(other) if other == name => mentions += 1,
                    Node::Unpack(value) if is_name(value) => unpacks += 1,
                    Node::Closure(closure) => changed |= closure.uses.iter().any(|item| item.name == name),
                    _ => {}
                });
            }
        });
    }

    (mentions, unpacks, changed)
}
