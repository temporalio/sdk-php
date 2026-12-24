use crate::ast::{Expr, Kind, Node, Parameter, Statement};
use std::collections::HashMap;

pub(super) fn named_values(body: &[Statement], parameters: &[Parameter], constants: &HashMap<String, Expr>) -> HashMap<String, Vec<Expr>> {
    let mut named = HashMap::new();
    for (index, statement) in body.iter().enumerate() {
        let (target, value) = match &statement.kind {
            Kind::Expression(Expr { node: Node::Assign(target, value), .. }) => (&**target, &**value),
            Kind::Foreach { array, value, .. } => (&**value, array),
            _ => continue,
        };
        let Node::Variable(name) = &target.node else { continue };
        let mentions = |node: &Node| matches!(node, Node::Variable(other) if other == name);
        let is_first = !value.any(&mut |node| mentions(node)) && !body[..index].iter().any(|statement| statement.any(&mut |node| mentions(node)));
        if !is_first || parameters.iter().any(|parameter| &parameter.name == name) {
            continue;
        }
        if let Some(values) = assigned_names(&body[index..], name, constants) {
            named.insert(name.clone(), values);
        }
    }

    named
}

fn assigned_names(body: &[Statement], name: &str, constants: &HashMap<String, Expr>) -> Option<Vec<Expr>> {
    let mentions = |expression: &Expr| expression.any(&mut |node| matches!(node, Node::Variable(other) if other == name));
    let (mut values, mut is_known): (Vec<Expr>, bool) = (vec![], true);
    for statement in body {
        statement.walk(&mut |statement| {
            is_known &= match &statement.kind {
                Kind::Foreach { array, key, value, .. } if matches!(&value.node, Node::Variable(other) if other == name) => {
                    let names = crate::prelude::listed_names(array, constants).filter(|_| !key.iter().any(mentions));
                    values.extend(names.iter().flatten().cloned());
                    names.is_some()
                }
                Kind::Foreach { key, value, .. } => !key.iter().chain([value.as_ref()]).any(mentions),
                Kind::Try { catches, .. } => !catches.iter().any(|catch| catch.variable.as_deref() == Some(name)),
                Kind::Unset(unset) => !unset.iter().any(mentions),
                Kind::Unsupported(_) => false,
                _ => true,
            };
            for expression in statement.expressions() {
                expression.walk(&mut |expression| match &expression.node {
                    Node::Assign(target, value) if matches!(&target.node, Node::Variable(other) if other == name) => match crate::prelude::names(value) {
                        Some(names) => values.extend(names),
                        None => is_known = false,
                    },
                    Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => is_known &= !mentions(target),
                    Node::Closure(closure) => is_known &= !closure.refers(name),
                    _ => {}
                });
            }
        });
    }

    is_known.then_some(values)
}
